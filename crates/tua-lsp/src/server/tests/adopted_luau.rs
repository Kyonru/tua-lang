use super::*;

const CONFIG: &str =
    "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"luajit\"\n";

fn pull(id: u64, uri: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "textDocument/diagnostic",
        "params": {"textDocument": {"uri": uri}}
    })
}

fn hover_after(id: u64, uri: &str, source: &str, needle: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"textDocument/hover","params":{
        "textDocument":{"uri":uri}, "position":lsp_position_after(source, needle)
    }})
}

fn assert_native_hover(output: &[Value], id: u64, expected: &str) {
    let reply = response_with_id(output, id);
    assert!(
        reply["result"]["contents"]["value"]
            .as_str()
            .is_some_and(|text| text.contains(expected)),
        "{reply}"
    );
}

fn native_items(output: &[Value], id: u64) -> &[Value] {
    let response = response_with_id(output, id);
    response["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("expected native completion list: {response}"))
}

#[test]
fn adopted_luau_hover_hides_missing_members_and_keeps_authored_dynamic_fields() {
    let project = TempProject::new("adopted-missing-member-hover");
    let source = r#"local record = { health = 10 }
local known = record.health
local typo = record.healht
local canvas = love.graphics.newCanvas(2, 2)
local invalid = canvas:getWidht()
local dynamic: { note: any } = { note = 1 }
local authored = dynamic.note
"#;
    project.write("tua.toml", &CONFIG.replace("luajit", "love11-luajit"));
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, project.uri()));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(hover_after(2, &uri, source, "record.hea"));
    server.send_without_drain(hover_after(3, &uri, source, "record.healh"));
    server.send_without_drain(hover_after(4, &uri, source, "canvas:getW"));
    server.send_without_drain(hover_after(5, &uri, source, "dynamic.no"));

    assert_native_hover(server.output(), 2, "health: number");
    assert_eq!(response_with_id(server.output(), 3)["result"], Value::Null);
    assert_eq!(response_with_id(server.output(), 4)["result"], Value::Null);
    assert_native_hover(server.output(), 5, "note: any");
}

#[test]
fn untitled_luau_uses_the_original_uri_and_current_buffer_ranges() {
    let project = TempProject::new("untitled-luau");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/main.tua",
        "local utf_target = true\nreturn utf_target\n",
    );
    let uri = "untitled:/drafts/Space%20Draft.tua";
    let sibling = "untitled:Untitled-2";
    let source = "local face = \"😀\"; local utf_target = 1\nlocal use = utf_target\n";
    let replacement = source.replace("utf_target = 1", "utf_target = 'ready'");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(uri, source));
    server.send(did_open(sibling, &replacement));
    server.send(hover_after(2, uri, source, "local utf_target"));
    server.send(hover_after(3, sibling, &replacement, "local utf_target"));
    assert_native_hover(server.output(), 2, "utf_target: number");
    assert_native_hover(server.output(), 3, "utf_target: string");

    let usage = "use = utf_target";
    server.send(definition_request(4, uri, source, usage, "use = ".len()));
    let definition = &response_with_id(server.output(), 4)["result"];
    let expected = json!({
        "start": lsp_position_of(source, "utf_target"),
        "end": lsp_position_after(source, "utf_target"),
    });
    assert_eq!(definition, &json!({"uri": uri, "range": expected}));

    server.send(rename_request(
        5,
        uri,
        source,
        usage,
        "use = ".len(),
        "score",
    ));
    let first = source.find("utf_target").unwrap();
    let last = source.rfind("utf_target").unwrap();
    let changes = &response_with_id(server.output(), 5)["result"]["changes"];
    let edits = [first, last].map(|start| {
        json!({
            "range": {
                "start": lsp_position_at_byte(source, start),
                "end": lsp_position_at_byte(source, start + "utf_target".len()),
            },
            "newText": "score",
        })
    });
    assert_eq!(changes, &json!({(uri): edits}));

    server.send(did_change(uri, &replacement, 2));
    server.send(hover_after(6, uri, &replacement, "use = utf_target"));
    server.send(pull(7, uri));
    assert_native_hover(server.output(), 6, "utf_target: string");
    assert!(document_diagnostic_items(server.output(), 7).is_empty());
}

#[test]
fn configured_project_defaults_to_luau_for_both_typed_suffixes() {
    let project = TempProject::new("native-editor-default-luau");
    project.write("tua.toml", "source = \"src\"\nout = \"build\"\n");
    let source = "local hp = if true then 42 else 0\nprint(hp)\n";
    let mut messages = vec![initialize_with_pull_diagnostics(1, project.uri(), true)];
    for (index, path) in ["src/player.tua", "src/enemy.luau"].into_iter().enumerate() {
        project.write(path, source);
        let uri = project.uri_for(path);
        messages.extend([
            did_open(&uri, source),
            pull((index * 2 + 2) as u64, &uri),
            hover_after((index * 2 + 3) as u64, &uri, source, "print(h"),
        ]);
    }
    let output = run_messages(messages);
    for id in [2, 4] {
        assert_eq!(response_with_id(&output, id)["result"]["items"], json!([]));
        assert_native_hover(&output, id + 1, "number");
    }
}

#[test]
fn both_loose_typed_suffixes_use_luau_with_the_default_editor_language_id() {
    let project = TempProject::new("native-editor-default-loose-luau");
    let source = "local hp = if true then 42 else 0\nprint(hp)\n";
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), true));
    for (index, path) in ["player.tua", "enemy.luau"].into_iter().enumerate() {
        project.write(path, source);
        let uri = project.uri_for(path);
        let id = (index * 2 + 2) as u64;
        server.send(did_open(&uri, source));
        server.send(pull(id, &uri));
        server.send(hover_after(id + 1, &uri, source, "print(h"));
        assert_eq!(
            response_with_id(server.output(), id)["result"]["items"],
            json!([])
        );
        assert_native_hover(server.output(), id + 1, "number");
        server.send(did_close(&uri));
    }
}

#[test]
fn adopted_dialogue_document_structure_uses_authored_prose() {
    let project = TempProject::new("adopted-dialogue-structure");
    project.write("tua.toml", CONFIG);
    let source = "@dialogue 1\n[start]\n: 😀 Hello, reader. (end)\n";
    project.write("src/start.tdialogue", source);
    let uri = project.uri_for("src/start.tdialogue");
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    let mut messages = vec![initialize_with_root(1, project.uri()), open];
    for (index, method) in [
        "documentSymbol",
        "foldingRange",
        "codeLens",
        "inlayHint",
        "semanticTokens/full",
        "selectionRange",
    ]
    .into_iter()
    .enumerate()
    {
        messages.push(
            json!({"jsonrpc":"2.0", "id":index + 2, "method":format!("textDocument/{method}"),
            "params":{"textDocument":{"uri":uri}, "positions":[{"line":2,"character":7}],
                "range":{"start":{"line":2,"character":0},"end":{"line":2,"character":24}}}}),
        );
    }
    let output = run_messages(messages);
    for id in 2..=5 {
        assert_eq!(response_with_id(&output, id)["result"], json!([]));
    }
    assert_eq!(response_with_id(&output, 6)["result"]["data"], json!([]));
    assert_eq!(
        response_with_id(&output, 7)["result"][0]["range"],
        json!({
            "start": {"line":2, "character":5}, "end": {"line":2, "character":10}
        })
    );
}

#[test]
fn loose_dialogue_uses_authored_flow_without_legacy_warming() {
    let workspace = TempProject::new("loose-dialogue-unrelated-workspace");
    let project = TempProject::new("loose-dialogue");
    let source = "@dialogue 1\n@text rich\n[start]\n// @id scene.hello\n: 🐸 café\n\
        // @id scene.continue\n-> Continue [target:finish]\n\n[finish]\n\
        // @id scene.goodbye\n: All done. (end)\n";
    project.write("scene.tdialogue", source);
    let uri = project.uri_for("scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, workspace.uri(), false));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    assert!(!server.server.workspace_warm_stats().enabled);
    server.send(definition_request(2, &uri, source, "target:finish", 8));
    assert_definition_text(server.output(), 2, &uri, source, "finish");
    server.send(rename_request(
        3,
        &uri,
        source,
        "target:finish",
        8,
        "ending",
    ));
    let changes = &response_with_id(server.output(), 3)["result"]["changes"][&uri];
    let changes = changes.as_array().unwrap();
    assert_eq!(changes.len(), 2);
    assert!(changes.iter().all(|edit| {
        range_text(source, &edit["range"]) == "finish" && edit["newText"] == "ending"
    }));

    let mut actions = code_action_request(4, &uri, 4, 5, 4, 9, Vec::new());
    actions["params"]["context"]["only"] = json!(["refactor.rewrite.dialogueText"]);
    server.send(actions);
    let actions = &response_with_id(server.output(), 4)["result"];
    let emphasis = actions
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["title"] == "Emphasis")
        .unwrap();
    let edit = &emphasis["edit"]["changes"][&uri][0];
    assert_eq!(edit["newText"], "[em]café[/em]");
    assert_eq!(
        edit["range"],
        json!({"start":{"line":4,"character":5}, "end":{"line":4,"character":9}})
    );

    let preview = |id| {
        json!({"jsonrpc":"2.0", "id":id, "method":"tua/dialoguePreview",
        "params":{"textDocument":{"uri":uri}}})
    };
    server.send(preview(5));
    let result = &response_with_id(server.output(), 5)["result"];
    assert_eq!(result["documentVersion"], 1);
    assert_eq!(result["preview"]["routes"][0]["target"], "finish");
    server.send(pull(6, &uri));
    assert_eq!(
        response_with_id(server.output(), 6)["result"]["items"],
        json!([])
    );

    let invalid = source.replace("target:finish", "target:unknown");
    server.send(did_change(&uri, &invalid, 2));
    server.send(pull(7, &uri));
    let finding = &response_with_id(server.output(), 7)["result"]["items"][0];
    assert_eq!(finding["code"], "TL5012");
    assert_eq!(range_text(&invalid, &finding["range"]), "unknown");
    let revised = source.replace("finish", "ending");
    server.send(did_change(&uri, &revised, 3));
    server.send(preview(8));
    let result = &response_with_id(server.output(), 8)["result"];
    assert_eq!(result["documentVersion"], 3);
    assert_eq!(result["preview"]["routes"][0]["target"], "ending");
    server.send(pull(9, &uri));
    assert_eq!(
        response_with_id(server.output(), 9)["result"]["items"],
        json!([])
    );
    assert!(!server.server.workspace_warm_stats().enabled);
    assert_eq!(
        fs::read_to_string(project.path.join("scene.tdialogue")).unwrap(),
        source
    );
}

#[test]
fn adopted_luau_standard_protocol_uses_actual_imported_types_and_formatter() {
    let project = TempProject::new("adopted-native-editor");
    project.write("tua.toml", CONFIG);
    project.write("src/player.tua", "return { hp = 12, name = \"A\" }\n");
    let source = "--!strict\nlocal player=require(\"./player\")\nlocal bad: number = player.name\nlocal hp=player.hp\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");

    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        hover_after(2, &uri, source, "local hp=player.h"),
        completion_request(3, &uri, source, "local hp=player."),
        pull(4, &uri),
        formatting_request(5, &uri),
        json!({"jsonrpc":"2.0","id":6,"method":"textDocument/implementation",
            "params":{"textDocument":{"uri":uri},"position":{"line":3,"character":9}}}),
    ]);

    let initialize = response_with_id(&output, 1);
    assert_eq!(initialize["result"]["capabilities"]["hoverProvider"], true);
    assert_eq!(
        initialize["result"]["capabilities"]["definitionProvider"],
        true
    );
    assert_eq!(
        initialize["result"]["capabilities"]["referencesProvider"],
        true
    );
    assert_eq!(
        initialize["result"]["capabilities"]["documentSymbolProvider"],
        true
    );
    assert_eq!(
        initialize["result"]["capabilities"]["implementationProvider"],
        true
    );
    assert_native_hover(&output, 2, "number");
    let items = native_items(&output, 3);
    let hp = items
        .iter()
        .find(|item| item["label"] == "hp")
        .expect("imported hp member");
    assert_eq!(hp["detail"], "number");
    assert!(items.iter().any(|item| item["label"] == "name"));
    let diagnostics = &response_with_id(&output, 4)["result"]["items"];
    assert!(
        diagnostics
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["message"]
                .as_str()
                .is_some_and(|message| message.contains("number") && message.contains("string"))),
        "{diagnostics}"
    );
    let edits = &response_with_id(&output, 5)["result"];
    assert!(edits[0]["newText"]
        .as_str()
        .unwrap()
        .contains("local hp = player.hp"));
    assert_eq!(response_with_id(&output, 6)["result"], json!([]));
}

#[test]
fn adopted_implementation_uses_checked_function_value_origins() {
    let project = TempProject::new("adopted-native-implementation");
    project.write("tua.toml", CONFIG);
    let exports = "local function create(): number\n  return 42\nend\nreturn { create = create }\n";
    project.write("src/exports.luau", exports);
    project.write("src/relay.tua", "return require(\"./exports\")\n");
    let source = r#"local module = require("./relay")
local function attack() end
local methods = {}
function methods:step() end
attack()
methods:step()
module.create()
local function dynamic(callback: () -> ())
  callback()
end
function repeated() end
function repeated() end
repeated()
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut messages = vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
    ];
    for (index, needle) in ["\natt", "\nmethods:st", "module.cr", "  callb", "\nrepea"]
        .into_iter()
        .enumerate()
    {
        messages.push(
            json!({"jsonrpc":"2.0", "id":index+2, "method":"textDocument/implementation",
            "params":{"textDocument":{"uri":uri}, "position":lsp_position_after(source, needle)}}),
        );
    }
    let output = run_messages(messages);
    let local = &response_with_id(&output, 2)["result"][0];
    assert_eq!(local["uri"], uri);
    assert_eq!(
        local["range"]["start"],
        lsp_position_after(source, "local function ")
    );
    let method = &response_with_id(&output, 3)["result"][0];
    assert_eq!(method["uri"], uri);
    assert_eq!(
        method["range"]["start"],
        lsp_position_after(source, "function methods:")
    );
    let import = &response_with_id(&output, 4)["result"][0];
    assert_eq!(import["uri"], project.uri_for("src/exports.luau"));
    assert_eq!(
        import["range"]["start"],
        lsp_position_after(exports, "local function ")
    );
    for id in [5, 6] {
        assert_eq!(response_with_id(&output, id)["result"], json!([]));
    }
}

#[test]
fn adopted_luau_uses_unsaved_dependency_and_incomplete_member_recovery() {
    let project = TempProject::new("adopted-overlay");
    project.write("tua.toml", CONFIG);
    project.write("src/player.tua", "return { hp = 12 }\n");
    let source = "--!strict\nlocal player = require(\"./player\")\nlocal use = player.\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let dependency = project.uri_for("src/player.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(completion_request(2, &uri, source, "player."));
    assert!(native_items(server.output(), 2)
        .iter()
        .any(|item| item["label"] == "hp"));
    server.send_without_drain(did_open(&dependency, "return { health = \"full\" }\n"));
    server.send_without_drain(completion_request(3, &uri, source, "player."));
    let after = native_items(server.output(), 3);
    assert!(
        after
            .iter()
            .any(|item| item["label"] == "health" && item["detail"] == "string"),
        "{after:?}"
    );
    assert!(!after.iter().any(|item| item["label"] == "hp"));
    server.send_without_drain(did_close(&dependency));
    server.send_without_drain(completion_request(4, &uri, source, "player."));
    assert!(native_items(server.output(), 4)
        .iter()
        .any(|item| item["label"] == "hp"));
}

#[test]
fn project_global_replaces_builtin_editor_facts_across_unsaved_edits() {
    let project = TempProject::new("adopted-owned-helper");
    project.write("tua.toml", CONFIG);
    project.write("src/vendor.lua", "return {}\n");
    project.write("src/main.tua", "return {}\n");
    let scene = "local view = Camera.new()\nCamera.\nreturn view\n";
    let complete = "local view = Camera.new()\nview.mine = true\nreturn view\n";
    project.write("src/scene.tua", scene);
    let uri = project.uri_for("src/scene.tua");
    let main = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, scene));
    server.send_without_drain(did_open(&main, "return {}\n"));

    let mut version = 2;
    for (step, source, builtin) in [
        (0, "return {}\n", true),
        (1, "Camera = require(\"./vendor\")\n", false),
        (
            2,
            "local Camera = require(\"./vendor\")\nreturn Camera\n",
            true,
        ),
        (3, "function Camera() end\n", false),
    ] {
        let id = 10 + step * 10;
        server.send_without_drain(did_change(&main, source, version));
        server.send_without_drain(did_change(&uri, scene, version));
        server.send_without_drain(completion_request(id, &uri, scene, "\nCamera."));
        server.send_without_drain(did_change(&uri, complete, version + 1));
        server.send_without_drain(hover_after(id + 1, &uri, complete, "= Came"));
        server.send_without_drain(semantic_tokens_request(id + 2, &uri));
        server.send_without_drain(pull(id + 3, &uri));
        version += 2;

        let members = native_items(server.output(), id);
        assert_eq!(
            members.iter().any(|item| item["label"] == "new"),
            builtin,
            "{source}: {members:?}"
        );
        let hover = &response_with_id(server.output(), id + 1)["result"];
        assert_eq!(
            hover.to_string().contains("Camera: any"),
            !builtin,
            "{source}: {hover}"
        );
        let reply = response_with_id(server.output(), id + 2);
        assert!(
            decoded_semantic_tokens(complete, reply)
                .iter()
                .any(|token| token.text == "Camera" && token.default_library == builtin),
            "{source}: {reply}"
        );
        let diagnostics = &response_with_id(server.output(), id + 3)["result"]["items"];
        assert_eq!(
            diagnostics
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["severity"] == 1),
            builtin,
            "{source}: {diagnostics}"
        );
    }
}

#[test]
fn repeated_generic_calls_check_optional_callbacks_every_time() {
    let project = TempProject::new("adopted-repeated-generic-calls");
    project.write("tua.toml", CONFIG);
    let source = r#"--!strict
type Page<A...> = { read enter: ((boolean, A...) -> ())?, read below: Page<A...>? }
type Field<T> = { read set: ((T) -> ())? }
local function open<A...>(_page: Page<A...>, ...: A...) end
local function assign<T>(_field: Field<T>, _value: T) end
local page = {
    enter = function(_first: boolean, level: number)
        print(level)
    end,
}
local typed: Page<number> = page
local field = {
    set = function(value: number)
        print(value)
    end,
}
open(page, 1)
open(page, 2)
open(typed, 3)
assign(field, 4)
open(page, "bad")
open(page)
open(typed, "bad")
assign(field, "bad")
local function later()
    open(page, true)
end
return later
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        pull(2, &uri),
    ]);
    let lines = response_with_id(&output, 2)["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["severity"] == 1)
        .map(|item| item["range"]["start"]["line"].as_u64().unwrap() as usize)
        .map(|line| source.lines().nth(line).unwrap().trim())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        lines.into_iter().collect::<Vec<_>>(),
        [
            "assign(field, \"bad\")",
            "open(page)",
            "open(page, \"bad\")",
            "open(page, true)",
            "open(typed, \"bad\")",
        ]
    );
}

#[test]
fn adopted_luau_config_overlay_changes_aliases_without_disk_write() {
    let project = TempProject::new("adopted-config-overlay");
    project.write("tua.toml", CONFIG);
    project.write(".luaurc", r#"{"aliases":{"model":"./src/first"}}"#);
    project.write("src/first/player.tua", "return { mana = 1 }\n");
    project.write("src/second/player.luau", "return { hp = 2 }\n");
    let source = "--!strict\nlocal player = require(\"@model/player\")\nlocal use = player.\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let config = project.uri_for(".luaurc");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(completion_request(2, &uri, source, "player."));
    assert!(native_items(server.output(), 2)
        .iter()
        .any(|item| item["label"] == "mana"));

    server.send_without_drain(did_open(&config, r#"{"aliases":{"model":"./src/second"}}"#));
    server.send_without_drain(completion_request(3, &uri, source, "player."));
    assert!(native_items(server.output(), 3)
        .iter()
        .any(|item| item["label"] == "hp"));

    server.send_without_drain(did_change(&config, "{", 2));
    server.send_without_drain(pull(4, &config));
    let report = response_with_id(server.output(), 4);
    assert!(
        !report["result"]["items"]
            .as_array()
            .expect("actual config diagnostic")
            .is_empty(),
        "{report}"
    );
    server.send_without_drain(completion_request(5, &uri, source, "player."));
    assert!(response_with_id(server.output(), 5).get("error").is_some());

    server.send_without_drain(did_close(&config));
    server.send_without_drain(completion_request(6, &uri, source, "player."));
    assert!(native_items(server.output(), 6)
        .iter()
        .any(|item| item["label"] == "mana"));
}

#[test]
fn mixed_roots_keep_explicit_and_default_luau_with_stock_lua() {
    let luau = TempProject::new("mixed-luau");
    let default_project = TempProject::new("mixed-default-luau");
    luau.write("tua.toml", CONFIG);
    default_project.write("tua.toml", "source = \"src\"\n");
    let native_source = "--!strict\nlocal score = if true then 1 else 2\nlocal value = score\n";
    let default_source = "local score: string = \"ready\"\nlocal value = score\nreturn value\n";
    luau.write("src/main.tua", native_source);
    default_project.write("src/main.luau", default_source);
    let stock_source = "local hp=1\nreturn hp\n";
    default_project.write("src/stock.lua", stock_source);
    let stock_uri = default_project.uri_for("src/stock.lua");
    let native_uri = luau.uri_for("src/main.tua");
    let default_uri = default_project.uri_for("src/main.luau");

    let output = run_messages(vec![
        initialize_with_workspace_folders(1, [default_project.uri(), luau.uri()]),
        did_open(&native_uri, native_source),
        did_open(&default_uri, default_source),
        did_open(&stock_uri, stock_source),
        hover_after(2, &native_uri, native_source, "local value = scor"),
        hover_after(3, &default_uri, default_source, "local value = scor"),
        pull(4, &default_uri),
        formatting_request(5, &stock_uri),
    ]);
    assert_eq!(
        response_with_id(&output, 1)["result"]["capabilities"]["definitionProvider"],
        true
    );
    assert_native_hover(&output, 2, "number");
    assert_native_hover(&output, 3, "string");
    assert_eq!(response_with_id(&output, 4)["result"]["items"], json!([]));
    assert_eq!(
        response_with_id(&output, 5)["result"][0]["newText"],
        "local hp = 1\nreturn hp\n"
    );
}

#[test]
fn adopted_luau_unicode_crlf_hover_and_push_diagnostics_do_not_warm_legacy() {
    let project = TempProject::new("adopted-unicode");
    project.write("tua.toml", CONFIG);
    let source = "--!strict\r\nlocal marker = \"🧪\"; local score = 1; local x = score\r\nlocal bad: number = \"wrong\"\r\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send_without_drain(hover_after(2, &uri, source, "local x = scor"));
    assert_native_hover(server.output(), 2, "number");
    let published = server
        .output()
        .iter()
        .rfind(|message| {
            message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == uri
        })
        .expect("native push diagnostics");
    assert!(
        published["params"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["message"]
                .as_str()
                .is_some_and(|text| text.contains("number") && text.contains("string"))),
        "{published}"
    );
    let stats = server.server.analysis.cache_stats();
    assert_eq!(
        stats.parse_misses, 0,
        "adopted native query must not parse with legacy engine"
    );
    assert_eq!(stats.type_environment_misses, 0);
    assert!(!server.server.workspace_warm_stats().enabled);
    assert!(!server.server.pattern_corpus.enabled);
}

#[test]
fn adopted_luau_scheduler_rejects_stale_dependency_response_and_cancels_native_job() {
    let project = TempProject::new("adopted-request-cancellation");
    project.write("tua.toml", CONFIG);
    project.write("src/player.tua", "return { hp = 1 }\n");
    let source = "--!strict\nlocal player = require(\"./player\")\nlocal hp = player.hp\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let dependency = project.uri_for("src/player.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.handle_message(did_open(&uri, source));
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());

    let request = hover_after(2, &uri, source, "local hp = player.h");
    assert!(scheduler.dispatch(&mut server, request, Some(1)).is_empty());
    server.handle_message(did_open(&dependency, "return { hp = \"full\" }\n"));
    scheduler.cancel_stale_native_requests(server.analysis.revision());
    let ServerEvent::RequestFinished(old) = event_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("old native worker finishes")
    else {
        panic!("expected request worker result");
    };
    let stale = scheduler.finish(&mut server, *old);
    assert_eq!(response_with_id(&stale, 2)["error"]["code"], -32801);

    let request = hover_after(3, &uri, source, "local hp = player.h");
    assert!(scheduler.dispatch(&mut server, request, Some(1)).is_empty());
    let cancelled = scheduler.cancel(&json!(3));
    assert_eq!(response_with_id(&cancelled, 3)["error"]["code"], -32800);
    let ServerEvent::RequestFinished(cancelled_worker) = event_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("cancelled native worker finishes")
    else {
        panic!("expected request worker result");
    };
    assert!(scheduler.finish(&mut server, *cancelled_worker).is_empty());

    let request = hover_after(4, &uri, source, "local hp = player.h");
    assert!(scheduler.dispatch(&mut server, request, Some(1)).is_empty());
    let ServerEvent::RequestFinished(current) = event_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("current native worker finishes")
    else {
        panic!("expected request worker result");
    };
    let fresh = scheduler.finish(&mut server, *current);
    assert_native_hover(&fresh, 4, "string");
}

#[test]
fn adopted_luau_in_place_build_output_is_not_an_authored_module_until_edited() {
    use tua_core::project_model::output_ownership::{fingerprint, MANIFEST};

    let project = TempProject::new("adopted-in-place");
    project.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\nout = \"src\"\ntarget = \"luajit\"\n",
    );
    project.write("src/player.tua", "return { hp = 1 }\n");
    let generated = "-- emitted by Tua\nreturn { hp = 1 }\n";
    project.write("src/player.lua", generated);
    project.write(
        &format!("src/{MANIFEST}"),
        &json!({
            "player.lua": fingerprint(&project.path.join("src/player.lua")).unwrap()
        })
        .to_string(),
    );
    let source = "--!strict\nlocal player = require(\"./player\")\nlocal hp = player.hp\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output_uri = project.uri_for("src/player.lua");

    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(hover_after(2, &uri, source, "local hp = player.h"));
    assert_native_hover(server.output(), 2, "number");
    server.send_without_drain(pull(3, &uri));
    assert!(!response_with_id(server.output(), 3)
        .to_string()
        .contains("TL2003"));

    // A read-only generated source view must not create a competing module.
    server.send_without_drain(did_open(&output_uri, generated));
    server.send_without_drain(hover_after(4, &uri, source, "local hp = player.h"));
    assert_native_hover(server.output(), 4, "number");

    // A changed overlay is authored input and must not be silently hidden.
    server.send_without_drain(did_change(&output_uri, "return { hp = \"edited\" }\n", 2));
    server.send_without_drain(pull(5, &uri));
    let collision = response_with_id(server.output(), 5);
    assert!(collision.to_string().contains("TL2003"), "{collision}");

    server.send_without_drain(did_close(&output_uri));
    server.send_without_drain(hover_after(6, &uri, source, "local hp = player.h"));
    assert_native_hover(server.output(), 6, "number");
    server.send_without_drain(pull(7, &uri));
    assert!(!response_with_id(server.output(), 7)
        .to_string()
        .contains("TL2003"));

    // A saved disk edit cannot be overwritten or treated as generated.
    project.write("src/player.lua", "return { hp = \"saved edit\" }\n");
    server.send_without_drain(watched_files_changed([(&output_uri, 2)]));
    server.send_without_drain(pull(8, &uri));
    let collision = response_with_id(server.output(), 8);
    assert!(collision.to_string().contains("TL2003"), "{collision}");
}

fn request_after(id: u64, method: &str, uri: &str, source: &str, needle: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":method,"params":{
        "textDocument":{"uri":uri}, "position":lsp_position_after(source, needle)
    }})
}

#[test]
fn adopted_luau_native_definition_and_type_definition_use_real_utf16_locations() {
    let project = TempProject::new("adopted-native-navigation");
    project.write("tua.toml", CONFIG);
    let dependency_source = "--!strict\r\nexport type Actor = { hp: number }\r\nlocal function attack(amount: number): number\r\n    return amount\r\nend\r\nlocal actor: Actor = { hp = 10 }\r\nreturn { caption = \"🧪\", attack = attack, actor = actor }\r\n";
    project.write("src/dep.tua", dependency_source);
    let source = "--!strict\nlocal dep = require(\"./dep\")\nlocal actor: dep.Actor = dep.actor\nlocal value = dep.attack(1)\nlocal hp = actor.hp\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let dep_uri = project.uri_for("src/dep.tua");

    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        request_after(2, "textDocument/definition", &uri, source, "./de"),
        request_after(3, "textDocument/typeDefinition", &uri, source, "dep.Ac"),
        request_after(4, "textDocument/definition", &uri, source, "dep.att"),
        request_after(5, "textDocument/definition", &uri, source, "actor.h"),
    ]);
    let module = &response_with_id(&output, 2)["result"];
    assert_eq!(module["uri"], dep_uri, "{module}");
    assert_eq!(module["range"]["start"], json!({"line":0,"character":0}));
    let alias = &response_with_id(&output, 3)["result"];
    assert_eq!(alias["uri"], dep_uri, "{alias}");
    assert_eq!(alias["range"]["start"]["line"], 1);
    let property = &response_with_id(&output, 4)["result"];
    assert_eq!(property["uri"], dep_uri, "{property}");
    assert_eq!(
        property["range"]["start"],
        lsp_position_of(dependency_source, "attack = attack")
    );
    assert_eq!(
        property["range"]["end"],
        lsp_position_after(dependency_source, "caption = \"🧪\", attack")
    );
    let field = &response_with_id(&output, 5)["result"];
    assert_eq!(field["uri"], dep_uri, "{field}");
    assert_eq!(
        field["range"]["start"],
        lsp_position_of(dependency_source, "hp: number")
    );
}

#[test]
fn adopted_luau_ecs_schema_labels_navigate_to_their_checked_aliases() {
    let project = TempProject::new("adopted-ecs-alias-navigation");
    project.write("tua.toml", CONFIG);
    let types = "export type Motion = { dx: number }\nreturn {}\n";
    project.write("src/types.tua", types);
    let source = r#"local Types = require("./types")
type Detail = { hp: number }
type Actor = { current: Detail }
local api = ECS
local Body = api.component("🧪Body", { actor = "Actor", motion = "Types.Motion" })
local shadow = {
  component = function(_name: string, options: { unrelated: string })
    return options
  end,
}
local unrelated = shadow.component("Fake", { unrelated = "Actor" })
return { Body = Body, unrelated = unrelated }
"#;
    project.write("src/components.luau", source);
    let uri = project.uri_for("src/components.luau");
    let types_uri = project.uri_for("src/types.tua");
    let mut references = request_after(6, "textDocument/references", &uri, source, "Types.Mo");
    references["params"]["context"] = json!({ "includeDeclaration": true });
    let mut rename = request_after(
        7,
        "textDocument/rename",
        &types_uri,
        types,
        "export type Mo",
    );
    rename["params"]["newName"] = json!("Velocity");
    let mut namespace = request_after(8, "textDocument/rename", &uri, source, "local Ty");
    namespace["params"]["newName"] = json!("Shared");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        did_open(&types_uri, types),
        request_after(2, "textDocument/definition", &uri, source, "actor = \"Ac"),
        request_after(3, "textDocument/typeDefinition", &uri, source, "Types.Mo"),
        request_after(4, "textDocument/hover", &uri, source, "Types.Mo"),
        request_after(
            5,
            "textDocument/definition",
            &uri,
            source,
            "unrelated = \"Ac",
        ),
        references,
        rename,
        namespace,
    ]);
    let local = &response_with_id(&output, 2)["result"];
    assert_eq!(local["uri"], uri, "{local}");
    assert_eq!(local["range"]["start"], lsp_position_of(source, "Actor ="));
    assert_eq!(
        local["range"]["end"],
        lsp_position_after(source, "type Actor")
    );
    let imported = &response_with_id(&output, 3)["result"];
    assert_eq!(imported["uri"], types_uri, "{imported}");
    assert_eq!(
        imported["range"]["start"],
        lsp_position_after(types, "export type ")
    );
    assert_eq!(
        imported["range"]["end"],
        lsp_position_after(types, "export type Motion")
    );
    let hover = &response_with_id(&output, 4)["result"];
    assert!(
        hover["contents"]["value"]
            .as_str()
            .unwrap()
            .contains("Motion"),
        "{hover}"
    );
    assert!(response_with_id(&output, 5)["result"].is_null());
    let references = response_with_id(&output, 6)["result"].as_array().unwrap();
    assert_eq!(references.len(), 2, "{references:?}");
    assert!(references.iter().any(|reference| {
        reference["uri"] == uri
            && reference["range"]["start"] == lsp_position_after(source, "motion = \"Types.")
            && reference["range"]["end"] == lsp_position_after(source, "motion = \"Types.Motion")
    }));
    let rename = response_with_id(&output, 7);
    let changes = &rename["result"]["changes"];
    assert_eq!(changes[&types_uri][0]["newText"], "Velocity", "{rename}");
    assert_eq!(changes[&uri][0]["newText"], "Velocity", "{changes}");
    assert_eq!(
        changes[&uri][0]["range"]["start"],
        lsp_position_after(source, "motion = \"Types."),
    );
    let namespace = response_with_id(&output, 8);
    let edits = namespace["result"]["changes"][&uri].as_array().unwrap();
    assert_eq!(edits.len(), 2, "{namespace}");
    assert!(edits.iter().all(|edit| edit["newText"] == "Shared"));
    assert!(edits.iter().any(|edit| {
        edit["range"]["start"] == lsp_position_after(source, "motion = \"")
            && edit["range"]["end"] == lsp_position_after(source, "motion = \"Types")
    }));
}

#[test]
fn adopted_luau_native_signature_preserves_generic_named_method_and_overload_types() {
    let project = TempProject::new("adopted-native-signatures");
    project.write("tua.toml", CONFIG);
    let source = r#"--!strict
local function id<T>(value: T): T
    return value
end
local n = id(1)
local Actor = {}
function Actor:move(dx: number, dy: number): number
    return dx + dy
end
local moved = Actor:move(1, 2)
local choose: ((value: number) -> number) & ((value: string) -> string) = nil :: any
local chosen = choose("one")
local incomplete = choose("two",
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        request_after(2, "textDocument/signatureHelp", &uri, source, "id("),
        request_after(
            3,
            "textDocument/signatureHelp",
            &uri,
            source,
            "Actor:move(1, ",
        ),
        request_after(4, "textDocument/signatureHelp", &uri, source, "choose(\"on"),
        request_after(
            5,
            "textDocument/signatureHelp",
            &uri,
            source,
            "choose(\"two\",",
        ),
    ]);
    let generic = &response_with_id(&output, 2)["result"];
    assert_eq!(
        generic["signatures"].as_array().unwrap().len(),
        1,
        "{generic}"
    );
    assert!(generic["signatures"][0]["label"]
        .as_str()
        .unwrap()
        .contains("<T>"));
    assert_eq!(
        generic["signatures"][0]["parameters"][0]["label"],
        "value: T"
    );
    let method = &response_with_id(&output, 3)["result"];
    assert_eq!(
        method["signatures"][0]["parameters"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "{method}"
    );
    assert_eq!(
        method["signatures"][0]["parameters"][1]["label"],
        "dy: number"
    );
    assert_eq!(method["activeParameter"], 1);
    assert!(!method["signatures"][0]["label"]
        .as_str()
        .unwrap()
        .contains("self"));
    for id in [4, 5] {
        let overloaded = &response_with_id(&output, id)["result"];
        let signatures = overloaded["signatures"].as_array().unwrap();
        assert_eq!(signatures.len(), 2, "{overloaded}");
        let active = overloaded["activeSignature"].as_u64().unwrap() as usize;
        assert_eq!(
            signatures[active]["parameters"][0]["label"], "value: string",
            "{overloaded}"
        );
    }
}

#[test]
fn adopted_luau_luacats_definition_targets_authored_metadata() {
    let project = TempProject::new("adopted-luacats-navigation");
    project.write("tua.toml", CONFIG);
    let lua = "-- authored Lua library\nlocal M = {}\n\n---@param amount number\n---@return number\nfunction M.bump(amount)\n    return amount + 1\nend\n\nreturn M\n";
    project.write("src/legacy.lua", lua);
    let source = "--!strict\nlocal lib = require(\"./legacy\")\nlocal answer = lib.bump(3)\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        request_after(2, "textDocument/definition", &uri, source, "lib.bu"),
        request_after(3, "textDocument/signatureHelp", &uri, source, "lib.bump("),
    ]);
    let target = &response_with_id(&output, 2)["result"];
    assert_eq!(target["uri"], project.uri_for("src/legacy.lua"), "{target}");
    let line = target["range"]["start"]["line"].as_u64().unwrap() as usize;
    assert!(
        (3..=5).contains(&line),
        "must navigate source-backed LuaCATS/function declaration, got {target}"
    );
    let signature = &response_with_id(&output, 3)["result"];
    assert!(
        signature["signatures"][0]["label"]
            .as_str()
            .unwrap()
            .contains("number"),
        "{signature}"
    );
}

#[test]
fn adopted_lua_body_checks_authored_luacats_parameters_and_imported_returns() {
    let project = TempProject::new("adopted-luacats-body");
    project.write("tua.toml", CONFIG);
    let provider = r#"--- Adds a step.
---@param input number starting counter
---@return number updated counter
local function advance(input)
  local nextValue = input + 1
  return nextValue
end

return { advance = advance }
"#;
    let consumer =
        "local Counter = require('./counter')\nlocal result = Counter.advance(1)\nreturn result\n";
    project.write("src/counter.lua", provider);
    project.write("src/main.tua", consumer);
    let provider_uri = project.uri_for("src/counter.lua");
    let consumer_uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&provider_uri, provider));
    server.send(did_open(&consumer_uri, consumer));
    server.send(hover_request(2, &provider_uri, provider, "nextValue ="));
    server.send(hover_request(3, &consumer_uri, consumer, "result ="));
    assert_hover_contains(server.output(), 2, "nextValue: number");
    assert_hover_contains(server.output(), 3, "result: number");

    let broken = provider.replace("input + 1", "string.upper(input)");
    server.send(did_change(&provider_uri, &broken, 2));
    server.send(text_document_diagnostic_request(4, &provider_uri));
    let reply = response_with_id(server.output(), 4);
    let diagnostics = reply["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100" && range_text(&broken, &diagnostic["range"]) == "input"
        }),
        "{diagnostics:?}"
    );
    server.send(hover_request(5, &provider_uri, &broken, "nextValue ="));
    assert_hover_contains(server.output(), 5, "nextValue: string");
    server.send(hover_request(6, &consumer_uri, consumer, "result ="));
    assert_hover_contains(server.output(), 6, "result: number");

    let luajit_source = format!("local serial = 1ULL\n\n{provider}");
    server.send(did_change(&provider_uri, &luajit_source, 3));
    server.send(text_document_diagnostic_request(7, &provider_uri));
    let reply = response_with_id(server.output(), 7);
    let diagnostics = reply["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(
        diagnostics.iter().all(|item| item["severity"] != 1),
        "{diagnostics:?}"
    );
    server.send(hover_request(8, &consumer_uri, consumer, "result ="));
    assert_hover_contains(server.output(), 8, "result: number");
}

#[test]
fn adopted_luajit_luacats_interface_checks_imported_exported_types() {
    let project = TempProject::new("adopted-luajit-luacats-import");
    project.write("tua.toml", CONFIG);
    let types = "export type Payload<T> = { hp: T }\nreturn {}\n";
    project.write("src/types.luau", types);
    let provider = r#"local Types = require("types")
local _serial = 1ULL

--- Keeps the supplied payload.
---@param input Types.Payload<number>
---@return Types.Payload<number>
local function preserve(input)
  return input
end

return { preserve = preserve }
"#;
    project.write("src/provider.lua", provider);
    let source = r#"local Provider = require("provider")
local result = Provider.preserve({ hp = 7 })
return result.hp
"#;
    project.write("src/main.tua", source);
    let provider_uri = project.uri_for("src/provider.lua");
    let types_uri = project.uri_for("src/types.luau");
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&provider_uri, provider));
    server.send(did_open(&types_uri, types));
    server.send(did_open(&uri, source));
    server.send(pull(2, &provider_uri));
    server.send(pull(3, &uri));
    server.send(hover_after(4, &uri, source, "return result.h"));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());
    assert!(document_diagnostic_items(server.output(), 3).is_empty());
    assert_native_hover(server.output(), 4, "hp: number");

    let changed = types.replace("hp: T", "hp: T, active: boolean");
    server.send(did_change(&types_uri, &changed, 2));
    server.send(pull(5, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 5);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("active"))
        }),
        "{diagnostics:?}"
    );

    let missing = provider.replace("\"types\"", "\"missing_types\"");
    server.send(did_change(&provider_uri, &missing, 2));
    server.send(pull(6, &provider_uri));
    let diagnostics = document_diagnostic_items(server.output(), 6);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL4002"
                && range_text(&missing, &diagnostic["range"]) == r#""missing_types""#
        }),
        "{diagnostics:?}"
    );
    assert!(diagnostics.iter().all(|diagnostic| {
        diagnostic["code"] != "TL3001"
            && !diagnostic["message"]
                .as_str()
                .unwrap_or("")
                .contains("__TuaLuaCatsImport")
    }));

    let unknown = provider.replace("Types.Payload", "Types.Missing");
    server.send(did_change(&provider_uri, &unknown, 3));
    server.send(pull(7, &provider_uri));
    let diagnostics = document_diagnostic_items(server.output(), 7);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && diagnostic["message"] == "Unknown type 'Types.Missing'"
                && range_text(&unknown, &diagnostic["range"]) == "Types.Missing<number>"
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn adopted_dynamic_requires_keep_unknown_results_and_exact_static_contracts() {
    let project = TempProject::new("adopted-dynamic-require");
    project.write("tua.toml", CONFIG);
    project.write("src/player.luau", "return { hp = 10 }\n");
    let main = r#"local moduleName = assert(arg[1])
local loaded = require(moduleName)
local player = require("player")
local hp = player.hp
if type(loaded) == "number" then
    local total = loaded + hp
    print(total)
end

local function replaceLoader()
    local function require(options: { key: string }): string
        return options.key
    end
    return require({ key = "ready" })
end

return { loaded = loaded, replaceLoader = replaceLoader }
"#;
    project.write("src/main.tua", main);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, main));
    server.send(pull(2, &uri));
    server.send(hover_request(3, &uri, main, "loaded ="));
    server.send(hover_after(4, &uri, main, "player.h"));
    server.send(hover_request(5, &uri, main, "total ="));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());
    assert_hover_contains(server.output(), 3, "loaded: unknown");
    assert_native_hover(server.output(), 4, "hp: number");
    assert_hover_contains(server.output(), 5, "total: number");

    let invalid = main.replace("require(moduleName)", "require({ moduleName })");
    server.send(did_change(&uri, &invalid, 2));
    server.send(pull(6, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 6);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && range_text(&invalid, &diagnostic["range"]) == "{ moduleName }"
        }),
        "{diagnostics:?}"
    );

    let missing = main.replace("require(\"player\")", "require(\"missing\")");
    server.send(did_change(&uri, &missing, 3));
    server.send(pull(7, &uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 7)),
        ["TL4002"]
    );
}

#[test]
fn adopted_stock_require_runs_side_effect_modules_with_discarded_results() {
    let project = TempProject::new("adopted-side-effect-require");
    project.write("tua.toml", CONFIG);
    project.write("src/startup.lua", "print('starting')\n");
    project.write("src/state.luau", "return { ready = true }\n");
    let source = "require('startup')\nlocal ready = require('state').ready\nreturn ready\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(pull(2, &uri));
    server.send(hover_request(3, &uri, source, "ready ="));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());
    assert_hover_contains(server.output(), 3, "ready: boolean");

    let consumed = format!("local startup = {source}");
    server.send(did_change(&uri, &consumed, 2));
    server.send(pull(4, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && range_text(&consumed, &diagnostic["range"]) == "require('startup')"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("Module does not return"))
        }),
        "{diagnostics:?}"
    );

    let missing = source.replace("'startup'", "'missing'");
    server.send(did_change(&uri, &missing, 3));
    server.send(pull(5, &uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 5)),
        ["TL4002"]
    );
}

#[test]
fn adopted_require_discards_empty_typed_runtime_module_results() {
    let project = TempProject::new("adopted-typed-side-effect-require");
    project.write("tua.toml", CONFIG);
    project.write("src/startup.tua", "print('starting')\n");
    project.write("src/setup.luau", "print('setting up')\n");
    project.write("src/only_types.d.luau", "export type Score = number\n");
    let source = "require('./startup')\nrequire('./setup')\nreturn true\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(pull(2, &uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    let consumed = "return require('./setup')\n";
    server.send(did_change(&uri, consumed, 2));
    server.send(pull(3, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && range_text(consumed, &diagnostic["range"]) == "require('./setup')"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("Module does not return"))
        }),
        "{diagnostics:?}"
    );

    let declaration = "require('./only_types')\nreturn true\n";
    server.send(did_change(&uri, declaration, 3));
    server.send(pull(4, &uri));
    assert!(document_diagnostic_items(server.output(), 4)
        .iter()
        .any(|diagnostic| diagnostic["severity"] == 1));
}

#[test]
fn adopted_stock_lua_recovers_imported_members_without_hiding_syntax_diagnostics() {
    let project = TempProject::new("adopted-stock-lua-member-recovery");
    project.write("tua.toml", CONFIG);
    project.write("src/state.lua", "return { score = 42, paused = false }\n");
    let source = "local State = require(\"./state\")\nreturn State.score\n";
    project.write("src/main.lua", source);
    let uri = project.uri_for("src/main.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "score\n"));
    assert_hover_contains(server.output(), 2, "score: number");

    let edited = source.replace("State.score", "State.");
    server.send(did_change(&uri, &edited, 2));
    server.send(completion_request(3, &uri, &edited, "return State."));
    server.send(text_document_diagnostic_request(4, &uri));
    server.send(completion_request(5, &uri, &edited, "return State."));
    for id in [3, 5] {
        let response = response_with_id(server.output(), id);
        let fields = response["result"]["items"]
            .as_array()
            .unwrap_or_else(|| panic!("{response}"));
        assert_eq!(
            fields
                .iter()
                .map(|field| field["label"].as_str().unwrap())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from(["paused", "score"]),
            "{response}"
        );
        assert!(
            fields.iter().any(|field| {
                field["label"] == "score"
                    && field["detail"]
                        .as_str()
                        .is_some_and(|detail| detail.contains("number"))
            }),
            "{response}"
        );
    }
    let diagnostics = &response_with_id(server.output(), 4)["result"]["items"];
    assert!(
        diagnostics
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["code"] == "TL0001"),
        "{diagnostics}"
    );

    let repaired = source.replace("State.score", "State.paused");
    server.send(did_change(&uri, &repaired, 3));
    server.send(hover_request(6, &uri, &repaired, "paused\n"));
    assert_hover_contains(server.output(), 6, "paused: boolean");
}

#[test]
fn adopted_lua_generic_body_preserves_context_and_imported_instantiations() {
    let project = TempProject::new("adopted-luacats-generic-body");
    project.write("tua.toml", CONFIG);
    let provider = r#"--!strict
---@generic Value
---@param input Value
---@return Value
local function retain(input)
  local nextValue = input
  return nextValue
end

return { retain = retain }
"#;
    let consumer = r#"local Identity = require("./identity")
local quantity = Identity.retain(1)
local name = Identity.retain("ember")
local record = Identity.retain({ label = "ready", count = 2 })
return quantity, name, record.label
"#;
    project.write("src/identity.lua", provider);
    project.write("src/main.tua", consumer);
    let provider_uri = project.uri_for("src/identity.lua");
    let consumer_uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&provider_uri, provider));
    server.send(did_open(&consumer_uri, consumer));
    server.send(hover_request(2, &provider_uri, provider, "nextValue ="));
    server.send(hover_request(3, &consumer_uri, consumer, "quantity ="));
    server.send(hover_request(4, &consumer_uri, consumer, "name ="));
    server.send(hover_request(5, &consumer_uri, consumer, "label\n"));
    assert_hover_contains(server.output(), 2, "nextValue: Value");
    assert_hover_contains(server.output(), 3, "quantity: number");
    assert_hover_contains(server.output(), 4, "name: string");
    assert_hover_contains(server.output(), 5, "label: string");

    let broken = provider.replace("= input", "= input.missing");
    server.send(did_change(&provider_uri, &broken, 2));
    server.send(text_document_diagnostic_request(6, &provider_uri));
    let reply = response_with_id(server.output(), 6);
    let diagnostics = reply["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && diagnostic["message"].as_str().unwrap().contains("Value")
                && range_text(&broken, &diagnostic["range"]) == "input.missing"
        }),
        "{diagnostics:?}"
    );
    server.send(hover_request(7, &consumer_uri, consumer, "quantity ="));
    assert_hover_contains(server.output(), 7, "quantity: number");
}

#[test]
fn adopted_lua_alias_body_keeps_authored_types_and_definition_ranges() {
    let project = TempProject::new("adopted-luacats-alias-body");
    project.write("tua.toml", CONFIG);
    let provider = r#"--!strict
---@alias Point { x: number, y: number }
---@param position Point
---@return number
local function read(position)
  return position.x
end

return { read = read }
"#;
    let consumer = r#"local Points = require("./points")
local distance = Points.read({ x = 1, y = 2 })
return distance
"#;
    project.write("src/points.lua", provider);
    project.write("src/main.luau", consumer);
    let provider_uri = project.uri_for("src/points.lua");
    let consumer_uri = project.uri_for("src/main.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&provider_uri, provider));
    server.send(did_open(&consumer_uri, consumer));
    server.send(hover_request(2, &provider_uri, provider, "x\nend"));
    server.send(definition_request(
        3,
        &provider_uri,
        provider,
        "position Point",
        11,
    ));
    server.send(hover_request(4, &consumer_uri, consumer, "distance ="));
    assert_hover_contains(server.output(), 2, "number");
    let field = &response_with_id(server.output(), 2)["result"];
    assert_eq!(range_text(provider, &field["range"]), "x");
    assert_definition_text(server.output(), 3, &provider_uri, provider, "Point");
    let declaration = &response_with_id(server.output(), 3)["result"];
    assert_eq!(declaration["range"]["start"]["line"], 1);
    assert_hover_contains(server.output(), 4, "distance: number");

    let mut type_definition =
        definition_request(5, &provider_uri, provider, "return position.x", 9);
    type_definition["method"] = json!("textDocument/typeDefinition");
    server.send(type_definition);
    assert_definition_text(server.output(), 5, &provider_uri, provider, "Point");

    let broken = provider.replace("position.x", "position.missing");
    server.send(did_change(&provider_uri, &broken, 2));
    server.send(text_document_diagnostic_request(6, &provider_uri));
    let diagnostics = document_diagnostic_items(server.output(), 6);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && diagnostic["message"].as_str().unwrap().contains("missing")
                && range_text(&broken, &diagnostic["range"]) == "position.missing"
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn stock_lua_numeric_string_literals_use_target_arithmetic() {
    let source =
        "local total = \"  +2.5e1 \" + 5\nlocal inverse = -\" -7 \"\nreturn total + inverse\n";
    for target in ["lua51", "luajit"] {
        let project = TempProject::new("stock-numeric-string-literals");
        project.write("tua.toml", &CONFIG.replace("luajit", target));
        project.write("src/main.lua", source);
        project.write("src/typed.tua", source);
        let stock = project.uri_for("src/main.lua");
        let typed = project.uri_for("src/typed.tua");
        let mut server = TestServer::new();
        server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
        server.send(did_open(&stock, source));
        server.send(did_open(&typed, source));
        server.send(pull(2, &stock));
        server.send(hover_after(3, &stock, source, "local tot"));
        server.send(hover_after(4, &stock, source, "local inv"));
        server.send(pull(5, &typed));
        let bad = source.replace("  +2.5e1 ", "broken");
        server.send(did_change(&stock, &bad, 2));
        server.send(pull(6, &stock));

        let diagnostics = document_diagnostic_items(server.output(), 2);
        assert!(diagnostics.is_empty(), "{target}: {diagnostics:?}");
        assert_native_hover(server.output(), 3, "total: number");
        assert_native_hover(server.output(), 4, "inverse: number");
        for id in [5, 6] {
            let diagnostics = document_diagnostic_items(server.output(), id);
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic["code"] == "TL1100"),
                "{target}: {diagnostics:?}"
            );
        }
    }
}

#[test]
fn adopted_luau_infers_heterogeneous_generic_packs_across_modules() {
    let project = TempProject::new("adopted-generic-return-packs");
    let provider = r#"--!strict
local function pass<T, Rest...>(first: T, ...: Rest...)
    return first, ...
end

local function requireValue<T, Rest...>(first: T, ...: Rest...)
    return assert(first, ...)
end

return { pass = pass, requireValue = requireValue }
"#;
    let source = r#"--!strict
local Packing = require("./packing")
local count, word, ready = Packing.pass(4, "ready", true)
local pressed, message = Packing.requireValue(count + 1, word)
print(pressed, #message, ready)
"#;
    project.write("tua.toml", CONFIG);
    project.write("src/packing.luau", provider);
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(pull(2, &uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    for (id, needle, ty) in [
        (3, "local cou", "count: number"),
        (4, "count, wo", "word: string"),
        (5, "word, rea", "ready: boolean"),
        (6, "local pres", "pressed: number"),
        (7, "pressed, mess", "message: string"),
    ] {
        server.send(hover_after(id, &uri, source, needle));
        assert_native_hover(server.output(), id, ty);
    }

    let wrong = format!("{source}local _mustBeNumber: number = message\n");
    server.send(did_change(&uri, &wrong, 2));
    server.send(pull(8, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 8);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL1100"]);
    let message = diagnostics[0]["message"].as_str().unwrap();
    assert!(
        message.contains("'string'") && message.contains("'number'"),
        "{message}"
    );
}

#[test]
fn loose_stock_lua_uses_native_luacats_without_legacy_warming() {
    let temp = TempProject::new("loose-stock-native");
    let workspace = TempProject::new("loose-stock-unrelated-workspace");
    let source = r#"---@param n number
---@return number
local function double(n)
    return n * 2
end

local result = double(4)
return result
"#;
    temp.write("main.lua", source);
    let uri = temp.uri_for("main.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, workspace.uri()));
    server.send(did_open(&uri, source));
    assert!(server
        .server
        .analysis
        .is_standalone_luau(&temp.path.join("main.lua")));
    assert!(!server.server.workspace_warm_stats().enabled);
    server.send(hover_after(2, &uri, source, "local res"));
    assert_native_hover(server.output(), 2, "result: number");
    server.send(definition_request(3, &uri, source, "double(4)", 1));
    assert_definition_text(server.output(), 3, &uri, source, "double");
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());

    let edited = source
        .replace("@param n number", "@param n string")
        .replace("@return number", "@return string")
        .replace("n * 2", "n .. \"!\"")
        .replace("double(4)", "double(\"hi\")");
    server.send(did_change(&uri, &edited, 2));
    server.send(hover_after(4, &uri, &edited, "local res"));
    assert_native_hover(server.output(), 4, "result: string");
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
    assert!(!server.server.workspace_warm_stats().enabled);

    server.send(did_change_configuration(
        json!({ "ignoredPaths": ["*.lua"] }),
    ));
    assert!(!server
        .server
        .analysis
        .is_standalone_luau(&temp.path.join("main.lua")));
    server.send(did_change_configuration(json!({ "ignoredPaths": [] })));
    server.send(hover_after(5, &uri, &edited, "local res"));
    assert_native_hover(server.output(), 5, "result: string");
    assert!(!server.server.workspace_warm_stats().enabled);

    let with_unused = format!("local unused = true\n{edited}");
    server.send(did_change(&uri, &with_unused, 3));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
    server.send(did_change_configuration(json!({
        "diagnostics": { "unusedLocals": true }
    })));
    assert_eq!(
        diagnostic_codes(&last_published_diagnostics(server.output(), &uri)),
        ["TL4005"]
    );
    server.send(did_change_configuration(json!({})));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
}

#[test]
fn shared_external_type_library_has_no_standalone_owner() {
    let first = TempProject::new("shared-library-first");
    let second = TempProject::new("shared-library-second");
    let library = TempProject::new("shared-library-source");
    let config = format!(
        "{CONFIG}\n[[type_libraries]]\npath = {}\ndeclaration_prefix = 'stats'\nruntime_prefix = 'stats'\n",
        json!(library.path)
    );
    first.write("tua.toml", &config);
    second.write("tua.toml", &config);
    let source = "---@meta stats\n---@type number\nlocal points = 7\nreturn points\n";
    library.write("stats.lua", source);
    let mut initialize = initialize_with_root(1, first.uri());
    initialize["params"]["workspaceFolders"] = json!([
        {"uri":first.uri(), "name":"first"},
        {"uri":second.uri(), "name":"second"}
    ]);
    let mut server = TestServer::new();
    server.send(initialize);
    let path = library.path.join("stats.lua");
    assert!(server.server.analysis.project_model_error().is_none());
    assert!(server.server.analysis.owning_workspace(&path).is_none());
    server.send(did_open(&library.uri_for("stats.lua"), source));
    assert!(!server.server.analysis.is_standalone_luau(&path));
    assert!(!server.server.analysis.is_luau_path(&path));
    assert!(!server.server.workspace_warm_stats().enabled);
}

#[test]
fn adopted_luau_generic_record_fields_keep_their_declaration_module() {
    let project = TempProject::new("adopted-generic-record-origins");
    let schema = "export type Node<T> = { value: T, next: Node<T>? }\nreturn {}\n";
    let source = r#"local Schema = require("./schema")

local function read(node: Schema.Node<number>)
    return node.value
end

local unrelated = { value = false }
print(unrelated.value)
return read
"#;
    let sibling = r#"local Schema = require("./schema")

local function read(node: Schema.Node<string>)
    return node.value
end

return read
"#;
    project.write("tua.toml", CONFIG);
    project.write("src/schema.luau", schema);
    project.write("src/main.tua", source);
    project.write("src/sibling.luau", sibling);
    let uri = project.uri_for("src/main.tua");
    let schema_uri = project.uri_for("src/schema.luau");
    let sibling_uri = project.uri_for("src/sibling.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(did_open(&sibling_uri, sibling));
    server.send(hover_after(2, &uri, source, "node.va"));
    server.send(hover_after(3, &sibling_uri, sibling, "node.va"));
    assert_native_hover(server.output(), 2, "value: number");
    assert_native_hover(server.output(), 3, "value: string");

    let offset = "node.".len();
    server.send(definition_request(4, &uri, source, "node.value", offset));
    server.send(definition_request(
        5,
        &sibling_uri,
        sibling,
        "node.value",
        offset,
    ));
    assert_definition_text(server.output(), 4, &schema_uri, schema, "value");
    assert_definition_text(server.output(), 5, &schema_uri, schema, "value");

    server.send(references_request(
        6,
        &uri,
        source,
        "node.value",
        offset,
        true,
    ));
    let references = response_with_id(server.output(), 6)["result"]
        .as_array()
        .unwrap();
    let locations = references
        .iter()
        .map(|reference| reference["uri"].as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(references.len(), 3, "{references:?}");
    assert_eq!(
        locations,
        BTreeSet::from([uri.as_str(), sibling_uri.as_str(), schema_uri.as_str()])
    );
}

#[test]
fn stock_lua_assert_preserves_argument_packs_and_truthy_types() {
    let source = r#"--!strict
local function findPlayer(available)
    local player = if available then { hp = 7 } else nil
    local note = if available then "ready" else "missing"
    return player, note, available
end

local checked = assert
local player, note, found = checked(findPlayer(true))
local health = player.hp

local possiblePlayer = findPlayer(true)
assert(possiblePlayer)
local again = possiblePlayer.hp

local value, flag, metadata = assert(8, false, { count = 9 })
print(health, note, found, again, value, flag, metadata.count)
"#;
    for (target, name) in [("lua51", "main.tua"), ("luajit", "main.luau")] {
        let project = TempProject::new("stock-assert-argument-packs");
        project.write("tua.toml", &CONFIG.replace("luajit", target));
        let path = format!("src/{name}");
        project.write(&path, source);
        let uri = project.uri_for(&path);
        let mut server = TestServer::new();
        server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
        server.send(did_open(&uri, source));
        server.send(pull(2, &uri));
        let diagnostics = document_diagnostic_items(server.output(), 2);
        assert!(diagnostics.is_empty(), "{target}: {diagnostics:?}");
        for (id, needle, ty) in [
            (3, "local hea", "health: number"),
            (4, "player, no", "note: string"),
            (5, "note, fo", "found: boolean"),
            (6, "local aga", "again: number"),
            (7, "value, fl", "flag: boolean"),
        ] {
            server.send(hover_after(id, &uri, source, needle));
            assert_native_hover(server.output(), id, ty);
        }

        let wrong = source.replace("local health = player.hp", "local health = player.hhp");
        server.send(did_change(&uri, &wrong, 2));
        server.send(pull(8, &uri));
        let diagnostics = document_diagnostic_items(server.output(), 8);
        assert_eq!(diagnostic_codes(&diagnostics), ["TL1100"]);
        assert!(diagnostics[0]["message"]
            .as_str()
            .unwrap()
            .contains("'{ hp: number }'"));

        let no_value = format!("{source}local _bad = checked()\n");
        server.send(did_change(&uri, &no_value, 3));
        server.send(pull(9, &uri));
        let diagnostics = document_diagnostic_items(server.output(), 9);
        assert_eq!(diagnostic_codes(&diagnostics), ["TL1100"]);
        assert!(diagnostics[0]["message"]
            .as_str()
            .unwrap()
            .contains("at least 1 argument"));
    }
}

#[test]
fn adopted_luacats_partial_contract_uses_native_body_inference() {
    let project = TempProject::new("adopted-luacats-partial-contract");
    project.write("tua.toml", CONFIG);
    let library = r#"local Players = {}

---@param name string source name
function Players.create(name)
  return { name = name, hp = 10 }
end

return Players
"#;
    let main = r#"local Players = require("players")
local player = Players.create("Ada")
return player.hp
"#;
    project.write("src/players.lua", library);
    project.write("src/main.lua", main);
    let uri = project.uri_for("src/main.lua");
    let provider = project.uri_for("src/players.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&provider, library));
    server.send(did_open(&uri, main));
    server.send(pull(2, &uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());
    server.send(hover_after(3, &uri, main, "return player.h"));
    assert_native_hover(server.output(), 3, "hp: number");
    server.send(signature_help_request(4, &uri, main, "Players.create("));
    let signature = &response_with_id(server.output(), 4)["result"]["signatures"][0];
    assert_eq!(
        signature["label"],
        "(name: string) -> { hp: number, name: string }"
    );
    assert_eq!(
        signature["parameters"][0]["documentation"]["value"],
        "source name"
    );
    server.send(definition_request(5, &uri, main, "Players.create", 9));
    assert_definition_text(server.output(), 5, &provider, library, "create");

    let edited = library.replace("hp = 10", "hp = \"ready\"");
    server.send(did_change(&provider, &edited, 2));
    server.send(hover_after(6, &uri, main, "return player.h"));
    assert_native_hover(server.output(), 6, "hp: string");

    let invalid = main.replace("create(\"Ada\")", "create(10)");
    server.send(did_change(&uri, &invalid, 2));
    server.send(pull(7, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 7);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100" && range_text(&invalid, &diagnostic["range"]) == "10"
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn adopted_luajit_module_exports_cdata_only_for_the_luajit_target() {
    let project = TempProject::new("adopted-luajit-cdata-exports");
    project.write("tua.toml", CONFIG);
    let runtime = "local token = 1ULL\nreturn { token = token }\n";
    project.write("src/runtime.lua", runtime);
    let main = "--!strict\nlocal Runtime = require('./runtime')\nlocal token = Runtime.token\nlocal numberToken: number = token\nreturn numberToken\n";
    project.write("src/main.tua", main);
    let config_uri = project.uri_for("tua.toml");
    let main_uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&main_uri, main));
    server.send(hover_after(2, &main_uri, main, "local tok"));
    assert_native_hover(server.output(), 2, "token: TuaLuaJitCdata");
    server.send(pull(3, &main_uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && diagnostic["message"].as_str().is_some_and(|message| {
                    message.contains("TuaLuaJitCdata") && message.contains("number")
                })
        }),
        "{diagnostics:?}"
    );

    project.write("tua.toml", &CONFIG.replace("luajit", "lua51"));
    server.send(watched_files_changed([(&config_uri, 2)]));
    server.send(pull(4, &main_uri));
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic["code"] == "TL1013"),
        "{diagnostics:?}"
    );

    project.write("tua.toml", CONFIG);
    server.send(watched_files_changed([(&config_uri, 2)]));
    server.send(hover_after(5, &main_uri, main, "local tok"));
    assert_native_hover(server.output(), 5, "token: TuaLuaJitCdata");
}

#[test]
fn stock_luajit_literal_hover_uses_exact_unreassigned_authored_bindings() {
    let project = TempProject::new("stock-luajit-local-literal-hover");
    project.write("tua.toml", CONFIG);
    let source = r#"local score = 7
local flags = 1ULL
goto ready
::ready::
do
    local score = "inner"
    print(score)
    score = "changed"
end
print("🧪", score, flags)
"#;
    project.write("src/main.lua", source);
    let uri = project.uri_for("src/main.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "score, flags"));
    server.send(hover_request(3, &uri, source, "flags)"));
    server.send(hover_after(4, &uri, source, "print(sco"));
    assert_hover_contains(server.output(), 2, "score: number");
    assert_hover_contains(server.output(), 3, "flags: TuaLuaJitCdata");
    assert!(response_with_id(server.output(), 4)["result"].is_null());
    for (id, marker, width) in [(2, "score, flags", 5), (3, "flags)", 5)] {
        let range = &response_with_id(server.output(), id)["result"]["range"];
        assert_eq!(range["start"], lsp_position_of(source, marker));
        assert_eq!(
            range["end"],
            lsp_position_with_offset(source, marker, width)
        );
    }

    let changed = source.replace("local score = 7", "local score = 'outer'");
    server.send(did_change(&uri, &changed, 2));
    server.send(hover_request(5, &uri, &changed, "score, flags"));
    assert_hover_contains(server.output(), 5, "score: string");
    assert_eq!(
        fs::read_to_string(project.path.join("src/main.lua")).unwrap(),
        source
    );
}

#[test]
fn stock_luajit_runtime_diagnostics_require_contracts_at_typed_imports() {
    let project = TempProject::new("adopted-stock-luajit-diagnostics");
    project.write("tua.toml", CONFIG);
    let runtime = "local serial = 1ULL\nprint(serial)\n";
    project.write("src/runtime.lua", runtime);
    let main = "local runtime = require('./runtime')\nreturn runtime\n";
    project.write("src/main.tua", main);
    let runtime_uri = project.uri_for("src/runtime.lua");
    let main_uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&runtime_uri, runtime));
    server.send(pull(2, &runtime_uri));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());

    server.send(did_change(&runtime_uri, "local serial = 1ULL\nprint(\n", 2));
    server.send(pull(3, &runtime_uri));
    let diagnostics = document_diagnostic_items(server.output(), 3);
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic["code"] == "TL0001"),
        "{diagnostics:?}"
    );

    server.send(did_change(&runtime_uri, runtime, 3));
    server.send(did_open(&main_uri, main));
    server.send(pull(4, &main_uri));
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1013"
                && range_text(main, &diagnostic["range"]) == "'./runtime'"
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn adopted_lua_script_checks_local_luacats_without_a_module_export() {
    let project = TempProject::new("adopted-luacats-script-body");
    project.write("tua.toml", CONFIG);
    let source = r#"---@param points number
---@return number
local function heal(points)
  local value = points + 1
  return value
end

print(heal(2))
"#;
    project.write("src/main.lua", source);
    let uri = project.uri_for("src/main.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(pull(2, &uri));
    server.send(hover_request(3, &uri, source, "value ="));
    assert!(document_diagnostic_items(server.output(), 2).is_empty());
    assert_hover_contains(server.output(), 3, "value: number");

    let broken = source.replace("points + 1", "points.missing");
    server.send(did_change(&uri, &broken, 2));
    server.send(pull(4, &uri));
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL1100"
                && range_text(&broken, &diagnostic["range"]) == "points.missing"
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn adopted_luau_signal_signature_hides_generated_receiver_preserving_checked_payload() {
    let project = TempProject::new("adopted-signal-signature");
    project.write("tua.toml", CONFIG);
    let source = r#"--!strict
local bus = signal()
bus:emit("score", 7)
bus:on("score", function(delta)
    local value: number = delta
    print(value)
end)
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        request_after(
            2,
            "textDocument/signatureHelp",
            &uri,
            source,
            "bus:on(\"score\", ",
        ),
    ]);
    let signature = &response_with_id(&output, 2)["result"];
    let parameters = signature["signatures"][0]["parameters"]
        .as_array()
        .expect("actual signal signature");
    assert_eq!(parameters.len(), 2, "{signature}");
    assert!(parameters[0]["label"].as_str().unwrap().contains("score"));
    assert!(
        parameters[1]["label"].as_str().unwrap().contains("number"),
        "{signature}"
    );
    assert_eq!(signature["activeParameter"], 1);
}

#[test]
fn adopted_luau_signal_pattern_signatures_name_visible_parameters() {
    let project = TempProject::new("adopted-signal-pattern-signatures");
    project.write("tua.toml", CONFIG);
    let source = r#"--!strict
local bus = signal()
bus:emit("ui:ready", 7)
local handler = function(count: number)
    print(count)
end
bus:registerPattern("ui:*", handler)
bus:emitPattern("ui:*", 7)
bus:removePattern("ui:*", handler)
bus:clearPattern("ui:*")
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let calls = [
        ("bus:registerPattern(\"ui:*\", ", Some("handler: ")),
        ("bus:emitPattern(\"ui:*\", ", Some("...: unknown")),
        ("bus:removePattern(\"ui:*\", ", Some("handler: ")),
        ("bus:clearPattern(", None),
    ];
    let mut messages = vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
    ];
    for (index, (call, _)) in calls.iter().enumerate() {
        messages.push(request_after(
            index as u64 + 2,
            "textDocument/signatureHelp",
            &uri,
            source,
            call,
        ));
    }
    let output = run_messages(messages);
    for (index, (_, second_label)) in calls.iter().enumerate() {
        let result = &response_with_id(&output, index as u64 + 2)["result"];
        let signature = &result["signatures"][0];
        assert!(
            signature["label"]
                .as_str()
                .unwrap()
                .contains("pattern: string"),
            "{signature}"
        );
        let parameters = signature["parameters"].as_array().unwrap();
        assert_eq!(parameters.len(), 1 + usize::from(second_label.is_some()));
        assert_eq!(parameters[0]["label"], "pattern: string");
        if let Some(label) = second_label {
            assert!(
                parameters[1]["label"].as_str().unwrap().starts_with(label),
                "{signature}"
            );
            assert_eq!(result["activeParameter"], 1);
        }
    }
}

#[test]
fn adopted_luau_state_machine_callback_keys_insert_contextual_snippets() {
    let project = TempProject::new("adopted-state-callback-snippet");
    project.write("tua.toml", CONFIG);
    let source = r#"local flow = stateMachine({
    initial = "ready",
    events = {
        { name = "start", from = "ready", to = "active" },
    },
    callbacks = {
        onenter
    },
})
local callback = flow.onenter
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let mut server = TestServer::new();
    let mut initialize = initialize_with_pull_diagnostics(1, project.uri(), true);
    initialize["params"]["capabilities"]["textDocument"]["completion"]["completionItem"]
        ["snippetSupport"] = json!(true);
    server.send_without_drain(initialize);
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(completion_request(2, &uri, source, "        onenter"));
    let items = native_items(server.output(), 2);
    let callback_key = items
        .iter()
        .find(|item| item["label"] == "onenteractive")
        .expect("configured callback key");
    assert_eq!(callback_key["insertTextFormat"], 2, "{callback_key}");
    assert_eq!(
        callback_key["insertText"],
        "onenteractive = function(self, event, from, to, ...)\n  $0\nend,"
    );
    server.send_without_drain(completion_request(3, &uri, source, "flow.onenter"));
    let items = native_items(server.output(), 3);
    let callback_member = items
        .iter()
        .find(|item| item["label"] == "onenteractive")
        .expect("ordinary instance member");
    assert!(
        callback_member.get("insertTextFormat").is_none(),
        "{callback_member}"
    );
}

#[test]
fn adopted_luau_lexical_references_respect_shadowing_and_namespace_identity() {
    let project = TempProject::new("adopted-lexical-references");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/dep.tua",
        "--!strict\nexport type Record = { hp: number }\nreturn { value = 1 }\n",
    );
    let source = r#"--!strict
local Types = require("./dep")
type Record = Types.Record
local marker = "🧪"; local score: number = 1
local function shadow(score: number): number
    return score
end
local item: Record = { hp = score }
print(score)
local other = Types.value
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let refs = |id, include, needle: &str| {
        let mut request = request_after(id, "textDocument/references", &uri, source, needle);
        request["params"]["context"] = json!({"includeDeclaration":include});
        request
    };
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        refs(2, true, "print(scor"),
        refs(3, false, "print(scor"),
        refs(4, true, "type Record = Ty"),
    ]);
    let outer = response_with_id(&output, 2)["result"]
        .as_array()
        .expect("outer refs");
    assert_eq!(outer.len(), 3, "{outer:?}");
    let declaration = lsp_position_after(source, "local marker = \"🧪\"; local ");
    assert!(outer
        .iter()
        .any(|location| location["range"]["start"] == declaration));
    assert!(!outer
        .iter()
        .any(|location| location["range"]["start"]["line"] == 4
            || location["range"]["start"]["line"] == 5));
    let uses = response_with_id(&output, 3)["result"]
        .as_array()
        .expect("uses only");
    assert_eq!(uses.len(), 2, "{uses:?}");
    let namespace = response_with_id(&output, 4)["result"]
        .as_array()
        .expect("namespace refs");
    assert_eq!(namespace.len(), 3, "{namespace:?}");
    assert_eq!(
        namespace
            .iter()
            .map(|location| location["range"]["start"]["line"].as_u64().unwrap())
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([1, 2, 9])
    );
}

#[test]
fn adopted_luau_safe_rename_updates_value_and_type_namespace_and_rejects_capture() {
    let project = TempProject::new("adopted-safe-rename");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/dep.tua",
        "--!strict\nexport type Record = { hp: number }\nreturn { value = 1 }\n",
    );
    let source = r#"--!strict
local Types = require("./dep")
type Record = Types.Record
local value = Types.value
local unused = 0
print(value)
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let rename = |id, replacement: &str, needle: &str| {
        let mut request = request_after(id, "textDocument/rename", &uri, source, needle);
        request["params"]["newName"] = json!(replacement);
        request
    };
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        request_after(
            2,
            "textDocument/prepareRename",
            &uri,
            source,
            "type Record = Ty",
        ),
        rename(3, "Library", "type Record = Ty"),
        rename(4, "unused", "print(val"),
        rename(5, "print", "print(val"),
        rename(6, "local", "print(val"),
        // Host globals have no qualified authored rename identity.
        rename(7, "other", "pri"),
    ]);
    let prepare = &response_with_id(&output, 2)["result"];
    assert_eq!(prepare["placeholder"], "Types", "{prepare}");
    assert_eq!(
        prepare["range"]["start"],
        lsp_position_after(source, "type Record = ")
    );
    let changes = &response_with_id(&output, 3)["result"]["changes"][&uri];
    let edits = changes.as_array().expect("qualified workspace edit");
    assert_eq!(edits.len(), 3, "{edits:?}");
    assert!(edits.iter().all(|edit| edit["newText"] == "Library"));
    let lines = edits
        .iter()
        .map(|edit| edit["range"]["start"]["line"].as_u64().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(lines, BTreeSet::from([1, 2, 3]));
    for id in 4..=7 {
        let reply = response_with_id(&output, id);
        assert_eq!(reply["error"]["code"], -32803, "{reply}");
        assert!(reply["result"].is_null());
    }
}

#[test]
fn adopted_luau_cross_module_alias_and_property_refs_rename_actual_source_identities() {
    let project = TempProject::new("adopted-cross-reference");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/dep.tua",
        "--!strict\nexport type Actor = { hp: number }\nlocal actor: Actor = { hp = 1 }\nreturn actor\n",
    );
    let source = r#"--!strict
local Dep = require("./dep")
local actor: Dep.Actor = Dep
local current = actor.hp
actor.hp = 2
local function id<Actor>(value: Actor): Actor
    return value
end
return current
"#;
    project.write("src/main.luau", source);
    let sibling = r#"--!strict
local D = require("./dep")
local sibling: D.Actor = D
local current = sibling["hp"]
local unrelated = { hp = "string" }
local other = unrelated.hp
return {current, other}
"#;
    project.write("src/sibling.tua", sibling);
    project.write(
        "src/unrelated.tua",
        "type Actor = { hp: boolean }\nreturn { hp = false }\n",
    );
    let uri = project.uri_for("src/main.luau");
    let dep_uri = project.uri_for("src/dep.tua");
    let sibling_uri = project.uri_for("src/sibling.tua");
    let refs = |id, needle: &str| {
        let mut request = request_after(id, "textDocument/references", &uri, source, needle);
        request["params"]["context"] = json!({"includeDeclaration":true});
        request
    };
    let rename = |id, needle: &str, replacement: &str| {
        let mut request = request_after(id, "textDocument/rename", &uri, source, needle);
        request["params"]["newName"] = json!(replacement);
        request
    };

    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(refs(2, "Dep.Ac"));
    server.send_without_drain(rename(3, "Dep.Ac", "Player"));
    server.send_without_drain(refs(4, "actor.h"));
    server.send_without_drain(rename(5, "actor.h", "health"));
    for (reference_id, rename_id, count, replacement) in [(2, 3, 4, "Player"), (4, 5, 5, "health")]
    {
        let reply = response_with_id(server.output(), reference_id);
        let references = reply["result"]
            .as_array()
            .unwrap_or_else(|| panic!("expected actual refs: {reply}"));
        assert_eq!(references.len(), count, "{references:?}");
        assert_eq!(
            references
                .iter()
                .map(|location| location["uri"].as_str().unwrap())
                .collect::<BTreeSet<_>>(),
            BTreeSet::from([uri.as_str(), dep_uri.as_str(), sibling_uri.as_str()])
        );
        let reply = response_with_id(server.output(), rename_id);
        let edits = reply["result"]["changes"]
            .as_object()
            .unwrap_or_else(|| panic!("expected workspace edit: {reply}"));
        assert_eq!(
            edits
                .values()
                .map(|items| items.as_array().unwrap().len())
                .sum::<usize>(),
            count
        );
        assert!(edits
            .values()
            .flat_map(|items| items.as_array().unwrap())
            .all(|edit| edit["newText"] == replacement));
        assert_eq!(edits.len(), 3);
    }
    let edits = &response_with_id(server.output(), 5)["result"]["changes"][sibling_uri.as_str()];
    assert_eq!(
        edits[0]["range"]["start"],
        lsp_position_after(sibling, "sibling[\"")
    );
    assert_eq!(
        edits[0]["range"]["end"],
        lsp_position_after(sibling, "sibling[\"hp")
    );

    // An unsaved dependent computed access makes a supposedly complete
    // property rename unsafe. No stale cross-module edit may escape.
    let changed = sibling.replace(
        "return {current, other}",
        "local key: string = \"hp\"\nlocal dynamic = sibling[key]\nreturn {current, other, dynamic}",
    );
    server.send_without_drain(did_open(&sibling_uri, &changed));
    server.send_without_drain(rename(6, "actor.h", "health"));
    let rejected = response_with_id(server.output(), 6);
    assert_eq!(rejected["error"]["code"], -32803, "{rejected}");
    assert!(rejected["error"]["message"]
        .as_str()
        .unwrap()
        .contains("computed"));
    server.send_without_drain(did_close(&sibling_uri));
    server.send_without_drain(rename(7, "actor.h", "health"));
    assert!(response_with_id(server.output(), 7)["result"]["changes"].is_object());
}

#[test]
fn adopted_luau_document_structure_and_inlay_hints_use_native_ast() {
    let project = TempProject::new("adopted-document-structure");
    project.write("tua.toml", CONFIG);
    let source = r#"--!strict
--#region model
export type Actor = {
    hp: number,
    name: string,
}
local actor: Actor = {
    hp = 10,
    name = "🧪",
}
--#endregion
local function move(target: Actor, amount: number)
    local nextHP = target.hp + amount
    return nextHP
end
local moved = move(actor, 2)
local function apply(callback: (number) -> number): number
    return callback(5)
end
local result = apply(function(value)
    local doubled = value * 2
    return doubled
end)
for index, item in ipairs({10,20}) do
    local observed = item + index
    print(observed)
end
"#
    .replace('\n', "\r\n");
    project.write("src/main.luau", &source);
    let uri = project.uri_for("src/main.luau");
    let request = |id, method, extra: Value| {
        let mut params = json!({"textDocument":{"uri":uri}});
        params
            .as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})
    };
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, &source),
        request(2, "textDocument/documentSymbol", json!({})),
        request(3, "textDocument/foldingRange", json!({})),
        request(
            4,
            "textDocument/selectionRange",
            json!({
                "positions":[lsp_position_after(&source,"target.h"),
                    lsp_position_after(&source,"local nextH")]
            }),
        ),
        request(
            5,
            "textDocument/inlayHint",
            json!({"range":{
                "start":{"line":11,"character":0},"end":{"line":26,"character":0}
            }}),
        ),
        request(
            6,
            "textDocument/inlayHint",
            json!({"range":{
                "start":{"line":15,"character":0},"end":{"line":15,"character":40}
            }}),
        ),
    ]);
    let reply = response_with_id(&output, 2);
    let symbols = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    let actor = symbols
        .iter()
        .find(|symbol| symbol["name"] == "Actor")
        .unwrap();
    assert_eq!(actor["children"][0]["name"], "hp");
    assert_eq!(
        actor["selectionRange"]["end"],
        lsp_position_after(&source, "export type Actor")
    );
    let move_symbol = symbols
        .iter()
        .find(|symbol| symbol["name"] == "move")
        .unwrap();
    let children = move_symbol["children"].as_array().unwrap();
    assert!(children.iter().any(|child| child["name"] == "target"));
    assert!(children.iter().any(|child| child["name"] == "nextHP"));
    let reply = response_with_id(&output, 3);
    let folds = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(folds
        .iter()
        .any(|fold| fold["kind"] == "region" && fold["startLine"] == 1 && fold["endLine"] == 10));
    let reply = response_with_id(&output, 4);
    let selections = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(selections.len(), 2);
    assert_eq!(
        selections[0]["range"]["start"],
        lsp_position_after(&source, "target.")
    );
    assert_eq!(
        selections[0]["range"]["end"],
        lsp_position_after(&source, "target.hp")
    );
    assert!(selections[0]["parent"]["parent"].is_object());
    let reply = response_with_id(&output, 5);
    let hints = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(hints.iter().any(|hint| hint["label"] == ": number"
        && hint["position"] == lsp_position_after(&source, "function(value")));
    assert!(hints.iter().any(|hint| hint["label"] == "amount:"
        && hint["kind"] == 2
        && hint["paddingRight"] == true
        && hint["position"] == lsp_position_after(&source, "move(actor, ")));
    assert!(hints.iter().any(|hint| hint["label"] == ": number"
        && hint["position"] == lsp_position_after(&source, "for index")));
    let reply = response_with_id(&output, 6);
    let narrow_hints = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(!narrow_hints.is_empty());
    assert!(narrow_hints
        .iter()
        .all(|hint| hint["position"]["line"] == 15));
}

#[test]
fn adopted_luau_document_queries_keep_projected_signal_spans_and_contextual_types() {
    let project = TempProject::new("adopted-document-signal");
    project.write("tua.toml", CONFIG);
    let source = r#"--!strict
local bus = signal()
bus:emit("score", 7)
local function register()
    bus:on("score", function(delta)
        local value = delta
        print(value)
    end)
end
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        json!({"jsonrpc":"2.0","id":2,"method":"textDocument/documentSymbol","params":{"textDocument":{"uri":uri}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"textDocument/inlayHint","params":{
            "textDocument":{"uri":uri},"range":{"start":{"line":0,"character":0},"end":{"line":9,"character":0}}
        }}),
    ]);
    let reply = response_with_id(&output, 2);
    let symbols = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    let register = symbols
        .iter()
        .find(|symbol| symbol["name"] == "register")
        .expect("authored function outline");
    assert_eq!(
        register["selectionRange"]["start"],
        lsp_position_after(source, "local function ")
    );
    assert_eq!(
        register["selectionRange"]["end"],
        lsp_position_after(source, "local function register")
    );
    let reply = response_with_id(&output, 3);
    let hints = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(hints.iter().any(|hint| hint["label"] == ": number"
        && hint["position"] == lsp_position_after(source, "function(delta")));
    assert!(hints
        .iter()
        .all(|hint| !hint["label"].as_str().unwrap().contains("factory")));
}

#[test]
fn adopted_luau_workspace_symbols_use_cached_ast_and_unsaved_module_declarations() {
    let project = TempProject::new("adopted-workspace-symbol-index");
    project.write("tua.toml", CONFIG);
    let source = "--!strict\nexport type Actor = { hp: number }\nlocal function playerDamage(amount: number): number\n    return amount\nend\nreturn {damage = playerDamage}\n";
    project.write("src/actors.tua", source);
    project.write(
        "src/main.luau",
        "--!strict\nlocal actors = require(\"./actors\")\nreturn actors\n",
    );
    let uri = project.uri_for("src/actors.tua");
    let search = |id, query| json!({"jsonrpc":"2.0","id":id,"method":"workspace/symbol","params":{"query":query}});
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(search(2, "plrDmg"));
    let reply = response_with_id(server.output(), 2);
    let symbols = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    let damage = symbols
        .iter()
        .find(|symbol| symbol["name"] == "playerDamage")
        .expect("unopened source declaration");
    assert_eq!(damage["location"]["uri"], uri);
    assert_eq!(
        damage["location"]["range"]["end"],
        lsp_position_after(source, "local function playerDamage")
    );
    server.send_without_drain(search(3, "damage"));
    let reply = response_with_id(server.output(), 3);
    let symbols = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(symbols
        .iter()
        .any(|symbol| symbol["name"] == "damage" && symbol["kind"] == 8));
    let changed = source
        .replace("playerDamage", "enemyHeal")
        .replace("damage =", "heal =");
    server.send_without_drain(did_open(&uri, &changed));
    server.send_without_drain(search(4, "plrDmg"));
    assert_eq!(response_with_id(server.output(), 4)["result"], json!([]));
    server.send_without_drain(search(5, "enemyHeal"));
    let reply = response_with_id(server.output(), 5);
    assert_eq!(reply["result"][0]["name"], "enemyHeal", "{reply}");
    server.send_without_drain(did_close(&uri));
    server.send_without_drain(search(6, "plrDmg"));
    let reply = response_with_id(server.output(), 6);
    assert_eq!(reply["result"][0]["name"], "playerDamage", "{reply}");
}

#[test]
fn adopted_luau_semantic_tokens_and_document_highlights_use_checked_ast_and_types() {
    let project = TempProject::new("adopted-semantic-highlights");
    project.write("tua.toml", CONFIG);
    let source = r#"--!strict
type Actor<T> = { hp: T, nested: { value: number }, optional: string? }
local actor: Actor<number> = { hp = 1, nested = { value = 2 } }
local function damage(amount: number): number
    local health = actor.hp
    actor.hp += amount
    actor["hp"] = actor.hp - 1
    local value = actor.nested.value
    print(health, value)
    return actor.hp
end
local result = damage(2)
local array: { number } = { result }
return array
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(semantic_tokens_request(2, &uri));
    let reply = response_with_id(server.output(), 2);
    let tokens = decoded_semantic_tokens(source, reply);
    assert_semantic_token(&tokens, "Actor", 0, true);
    assert_semantic_token(&tokens, "damage", 1, true);
    assert_semantic_token(&tokens, "amount", 3, true);
    assert!(tokens
        .iter()
        .any(|token| token.text == "hp" && token.token_type == 4 && token.modification));
    assert!(tokens
        .iter()
        .any(|token| token.text == "print" && token.token_type == 1 && token.default_library));
    assert!(tokens
        .iter()
        .all(|token| !token.text.contains('<') && !token.text.contains('?')));
    server.send_without_drain(request_after(
        3,
        "textDocument/documentHighlight",
        &uri,
        source,
        "actor.h",
    ));
    let reply = response_with_id(server.output(), 3);
    let highlights = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(highlights.len(), 7);
    assert!(highlights
        .iter()
        .all(|item| range_text(source, &item["range"]) == "hp"));
    assert_eq!(
        highlights.iter().filter(|item| item["kind"] == 3).count(),
        4
    );
    assert_eq!(
        highlights.iter().filter(|item| item["kind"] == 2).count(),
        3
    );
    let first = response_with_id(server.output(), 2)["result"].clone();
    let before_data = semantic_token_data(&first);
    let result_id = semantic_tokens_result_id(&first);
    let changed = source.replace(
        "local value = actor.nested.value",
        "local marker = \"🧪\"; local value = actor.nested.value",
    );
    server.send_without_drain(did_change(&uri, &changed, 2));
    server.send_without_drain(semantic_tokens_delta_request(4, &uri, &result_id));
    server.send_without_drain(semantic_tokens_request(5, &uri));
    server.send_without_drain(semantic_tokens_range_request(
        6,
        &uri,
        lsp_position_of(&changed, "value = actor"),
        lsp_position_after(&changed, "local marker = \"🧪\"; local value"),
    ));
    let delta = &response_with_id(server.output(), 4)["result"];
    assert_eq!(
        apply_semantic_token_edits(before_data, semantic_token_edits(delta)),
        semantic_token_data(&response_with_id(server.output(), 5)["result"])
    );
    let data = semantic_token_data(&response_with_id(server.output(), 6)["result"]);
    assert_eq!(data.len(), 5);
    assert_eq!(
        data[1],
        lsp_position_of(&changed, "value = actor")["character"]
    );
    assert_eq!(data[2], 5);
}

#[test]
fn adopted_luau_signal_semantic_tokens_recover_exact_authored_method_names() {
    let project = TempProject::new("adopted-signal-semantic-tokens");
    project.write("tua.toml", CONFIG);
    let source = r#"--!strict
local bus = signal()
bus:emit("score", 7)
bus:on("score", function(delta)
    local value = delta
    print(value)
end)
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        semantic_tokens_request(2, &uri),
    ]);
    let tokens = decoded_semantic_tokens(source, response_with_id(&output, 2));
    assert_semantic_token(&tokens, "emit", 5, false);
    assert_semantic_token(&tokens, "on", 5, false);
    assert_semantic_token(&tokens, "delta", 3, true);
    assert!(tokens
        .iter()
        .all(|token| !token.text.starts_with("__TuaM1Domain")));
}

#[test]
fn adopted_luau_call_hierarchy_uses_real_cross_module_function_identities_and_revisions() {
    let project = TempProject::new("adopted-native-call-hierarchy");
    project.write("tua.toml", CONFIG);
    let dependency = r#"--!strict
local function attack(value: number): number
    return value
end
local function localCaller(): number
    return attack(1)
end
local Actor = {}
function Actor:move(value: number): number
    return attack(value)
end
return { attack = attack, Actor = Actor, localCaller = localCaller }
"#;
    let source = r#"--!strict
local dep = require("./dep")
local function run(dynamic: any): number
    dynamic.attack(99)
    return dep.attack(2) + dep.Actor:move(3)
end
return run
"#;
    let sibling = r#"--!strict
local dep = require("./dep")
local function siblingCaller(): number
    return dep.attack(3)
end
local other = { attack = function(value: number) return value end }
local function unrelated(): number
    return other.attack(9)
end
return {siblingCaller, unrelated}
"#;
    project.write("src/dep.tua", dependency);
    project.write("src/main.luau", source);
    project.write("src/sibling.luau", sibling);
    let dep_uri = project.uri_for("src/dep.tua");
    let uri = project.uri_for("src/main.luau");
    let sibling_uri = project.uri_for("src/sibling.luau");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(prepare_call_hierarchy_request(
        2,
        &uri,
        source,
        "dep.attack(2)",
        5,
    ));
    let attack = first_call_hierarchy_item(server.output(), 2);
    assert_eq!(attack["name"], "attack");
    assert_eq!(attack["uri"], dep_uri);
    assert_eq!(range_text(dependency, &attack["selectionRange"]), "attack");
    server.send_without_drain(call_hierarchy_incoming_request(3, attack.clone()));
    let reply = response_with_id(server.output(), 3);
    let calls = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    let names = call_hierarchy_from_names(calls);
    assert!(names.contains(&"run"));
    assert!(names.contains(&"localCaller"));
    assert!(names.contains(&"Actor:move"));
    assert!(names.contains(&"siblingCaller"));
    assert_eq!(names.len(), 4);
    assert_call_hierarchy_range_text(calls, "run", source, "attack");
    assert_call_hierarchy_range_text(calls, "siblingCaller", sibling, "attack");
    server.send_without_drain(prepare_call_hierarchy_request(
        4,
        &uri,
        source,
        "run(dynamic",
        1,
    ));
    let run = first_call_hierarchy_item(server.output(), 4);
    server.send_without_drain(call_hierarchy_outgoing_request(5, run));
    let reply = response_with_id(server.output(), 5);
    let outgoing = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(
        call_hierarchy_to_names(outgoing),
        vec!["attack", "Actor:move"]
    );
    assert_call_hierarchy_outgoing_range_text(outgoing, "Actor:move", source, "move");

    let changed = sibling.replace("siblingCaller", "changedCaller");
    server.send_without_drain(did_open(&sibling_uri, &changed));
    server.send_without_drain(call_hierarchy_incoming_request(6, attack));
    let stale = response_with_id(server.output(), 6);
    assert_eq!(stale["error"]["code"], -32801, "{stale}");
    server.send_without_drain(prepare_call_hierarchy_request(
        7,
        &uri,
        source,
        "dep.attack(2)",
        5,
    ));
    let attack = first_call_hierarchy_item(server.output(), 7);
    server.send_without_drain(call_hierarchy_incoming_request(8, attack));
    let reply = response_with_id(server.output(), 8);
    let calls = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    let names = call_hierarchy_from_names(calls);
    assert!(names.contains(&"changedCaller"));
    assert!(!names.contains(&"siblingCaller"));
}

#[test]
fn adopted_luau_document_links_use_exact_resolved_literals_and_lexical_require() {
    let project = TempProject::new("adopted-native-document-links");
    project.write("tua.toml", CONFIG);
    project.write("src/player.tua", "return { hp = 1 }\n");
    project.write("src/legacy.lua", "return { score = 2 }\n");
    let source = r#"--!strict
local player = require("./pl\x61yer")
local legacy = require([=[./legacy]=])
local missing = require("./missing")
do
    local function require(value: string): string
        return value
    end
    local shadow = require("./player")
    print(shadow)
end
return { player, legacy, missing }
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        document_link_request(2, &uri),
    ]);
    let reply = response_with_id(&output, 2);
    let links = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(links.len(), 2, "{links:?}");
    let player = links
        .iter()
        .find(|link| link["target"] == project.uri_for("src/player.tua"))
        .unwrap();
    let legacy = links
        .iter()
        .find(|link| link["target"] == project.uri_for("src/legacy.lua"))
        .unwrap();
    assert_eq!(range_text(source, &player["range"]), "./pl\\x61yer");
    assert_eq!(range_text(source, &legacy["range"]), "./legacy");
}

#[test]
fn adopted_luau_asset_queries_use_checked_loader_identity_and_captured_index() {
    let project = TempProject::new("adopted-native-asset-query");
    project.write(
        "tua.toml",
        "language = \"luau\"\nsource = \".\"\nout = \"build\"\n",
    );
    project.write("assets/player.png", "");
    project.write("assets/pulse.wav", "");
    project.write("build/assets/generated.png", "");
    let source = r#"--!strict
local texture = image("assets/player.png")
local loader = love.graphics.newImage
local alias = loader("assets/player.png")
local partial = image("assets/p")
local function image(path: string): string
    return path
end
local fake = image("assets/player.png")
return {texture, alias, partial, fake}
"#;
    project.write("main.luau", source);
    let uri = project.uri_for("main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        hover_after(2, &uri, source, "local texture = image(\"assets/player"),
        hover_after(3, &uri, source, "local alias = loader(\"assets/player"),
        completion_request(4, &uri, source, "local partial = image(\"assets/p"),
        request_after(
            5,
            "textDocument/definition",
            &uri,
            source,
            "local alias = loader(\"assets/player",
        ),
        hover_after(6, &uri, source, "local fake = image(\"assets/player"),
    ]);
    for id in [2, 3] {
        let reply = response_with_id(&output, id);
        let hover = reply["result"]["contents"]["value"]
            .as_str()
            .unwrap_or_else(|| panic!("{reply}"));
        assert!(
            hover.contains("assets/player.png")
                && hover.contains("Image")
                && hover.contains("valid"),
            "{hover}"
        );
    }
    let items = native_items(&output, 4);
    assert_eq!(
        items
            .iter()
            .map(|item| item["label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["assets/player.png"]
    );
    assert_eq!(items[0]["textEdit"]["newText"], "assets/player.png");
    assert_eq!(items[0]["detail"], "image asset path -> Image");
    assert!(items[0]["documentation"]["value"]
        .as_str()
        .unwrap()
        .contains("Supported image asset"));
    assert!(items[0]["data"].is_null());
    let reply = response_with_id(&output, 5);
    assert_eq!(
        reply["result"]["uri"],
        project.uri_for("assets/player.png"),
        "{reply}"
    );
    let shadow = response_with_id(&output, 6);
    assert!(!shadow.to_string().contains("status: valid"), "{shadow}");
}

#[test]
fn adopted_luau_code_actions_use_actual_diagnostics_and_preserve_require_side_effects() {
    let project = TempProject::new("adopted-native-code-actions");
    project.write("tua.toml", CONFIG);
    project.write(
        ".luaurc",
        r#"{"lint":{"LocalUnused":true,"FunctionUnused":true,"ImportUnused":true}}"#,
    );
    project.write("src/dep.tua", "print(\"module side effect\")\nreturn {}\n");
    let source = r#"--!strict
local unused = 1
local sideEffect = print("keep")
local dep = require("./dep")
local function unusedFunction(): number
    return 1
end
local actor = { health = 10 }
local value = actor.Health
print(value)
local clash = 1
local _clash = 2
print(_clash)
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        code_action_request_with_only(2, &uri, &["quickfix"], vec![]),
        code_action_request_with_only(3, &uri, &["source.organizeImports"], vec![]),
        code_action_request_with_only(4, &uri, &["source.sortImports"], vec![]),
        code_action_request_with_only(5, &uri, &["source.fixAll"], vec![]),
    ]);
    let reply = response_with_id(&output, 2);
    let actions = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    let find = |title: &str| {
        actions
            .iter()
            .find(|action| action["title"] == title)
            .unwrap_or_else(|| panic!("missing {title}: {actions:?}"))
    };
    let typo = find("Change 'Health' to 'health'");
    let edit = &typo["edit"]["changes"][uri.as_str()][0];
    assert_eq!(range_text(source, &edit["range"]), "Health");
    assert_eq!(edit["newText"], "health");
    let unused = find("Remove unused local 'unused'");
    assert_eq!(
        range_text(source, &unused["edit"]["changes"][uri.as_str()][0]["range"]),
        "local unused = 1"
    );
    assert!(!actions
        .iter()
        .any(|action| action["title"] == "Remove unused local 'sideEffect'"));
    assert!(!actions
        .iter()
        .any(|action| action["title"] == "Prefix 'clash' with '_'"));
    let prefix = find("Prefix 'sideEffect' with '_'");
    assert_eq!(prefix["edit"]["changes"][uri.as_str()][0]["newText"], "_");
    let reply = response_with_id(&output, 3);
    let imports = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(imports.len(), 1);
    let edit = &imports[0]["edit"]["changes"][uri.as_str()][0];
    assert_eq!(range_text(source, &edit["range"]), "local dep = ");
    assert_eq!(edit["newText"], "");
    assert_eq!(response_with_id(&output, 4)["result"], json!([]));
    let reply = response_with_id(&output, 5);
    let aggregate = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    let edits = aggregate[0]["edit"]["changes"][uri.as_str()]
        .as_array()
        .unwrap();
    assert!(!edits.is_empty() && edits.iter().all(|edit| edit["newText"] == "_"));
}

#[test]
fn adopted_luau_checks_and_repairs_love_callback_declarations() {
    let project = TempProject::new("adopted-love-callbacks");
    project.write("tua.toml", &CONFIG.replace("luajit", "love11-luajit"));
    let source = r#"function love.udpate(_dt: number)
end

function love.draw(_extra: string)
end

function love.keypressed(key: number)
  print(key)
end

local function shadow()
  local love = {}
  function love.udpate(key: number)
    return key
  end
  return love.udpate(1)
end
return shadow()
"#;
    let fixed = source
        .replacen("love.udpate", "love.update", 1)
        .replace("_extra: string", "_extra: string?")
        .replacen("key: number", "key: string", 1);
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(pull(2, &uri));
    server.send_without_drain(code_action_request_with_only(
        3,
        &uri,
        &["quickfix"],
        vec![],
    ));
    let report = response_with_id(server.output(), 2);
    let diagnostics = report["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(diagnostics.len(), 3, "{report}");
    for (diagnostic, (name, severity)) in
        diagnostics
            .iter()
            .zip([("udpate", 2), ("draw", 1), ("keypressed", 1)])
    {
        assert_eq!(diagnostic["code"], "TL5006", "{diagnostic}");
        assert_eq!(diagnostic["severity"], severity, "{diagnostic}");
        assert_eq!(range_text(source, &diagnostic["range"]), name);
    }
    assert!(diagnostics[2]["message"]
        .as_str()
        .unwrap()
        .contains("scancode: Scancode"));
    let reply = response_with_id(server.output(), 3);
    let actions = reply["result"].as_array().unwrap();
    let correction = actions
        .iter()
        .find(|action| action["title"] == "Rename to `love.update`")
        .unwrap_or_else(|| panic!("{reply}"));
    let edit = &correction["edit"]["changes"][uri.as_str()][0];
    assert_eq!(range_text(source, &edit["range"]), "udpate");
    assert_eq!(edit["newText"], "update");
    server.send_without_drain(did_change(&uri, &fixed, 2));
    server.send_without_drain(pull(4, &uri));
    server.send_without_drain(code_action_request_with_only(
        5,
        &uri,
        &["quickfix"],
        vec![],
    ));
    assert_eq!(
        response_with_id(server.output(), 4)["result"]["items"],
        json!([])
    );
    let reply = response_with_id(server.output(), 5);
    let actions = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert!(
        actions.iter().all(|action| action["title"]
            .as_str()
            .is_some_and(|title| title.starts_with("Add type annotation "))),
        "{reply}"
    );
}

#[test]
fn adopted_luau_suggests_colon_for_missing_love_method_receiver() {
    let project = TempProject::new("adopted-love-method-receiver");
    project.write("tua.toml", &CONFIG.replace("luajit", "love11-luajit"));
    let source = r#"local pictures = require("./pictures")
local sprite = pictures.sprite
sprite.setFilter("nearest", "linear")
sprite.setFilter(sprite, "nearest", "linear")
local localObject = { setFilter = function(_filter: string) end }
localObject.setFilter("nearest")
"#;
    project.write(
        "src/pictures.luau",
        "return { sprite = love.graphics.newImage(love.image.newImageData(8, 8)) }\n",
    );
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(pull(2, &uri));
    server.send_without_drain(code_action_request_with_only(
        3,
        &uri,
        &["quickfix"],
        vec![],
    ));

    let report = response_with_id(server.output(), 2);
    let diagnostics = report["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"));
    let dot = diagnostics
        .iter()
        .find(|item| item["code"] == "TL4018")
        .unwrap_or_else(|| panic!("{report}"));
    assert_eq!(dot["severity"], 2);
    assert_eq!(dot["range"]["start"]["line"], 2);
    assert_eq!(range_text(source, &dot["range"]), "setFilter");
    assert_eq!(diagnostics.len(), 2, "{report}");
    let reply = response_with_id(server.output(), 3);
    let actions = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    let fix = actions
        .iter()
        .find(|item| item["title"] == "Use colon method call")
        .unwrap_or_else(|| panic!("{reply}"));
    let edit = &fix["edit"]["changes"][uri.as_str()][0];
    assert_eq!(range_text(source, &edit["range"]), ".");
    assert_eq!(edit["newText"], ":");

    let corrected = source.replacen("sprite.setFilter", "sprite:setFilter", 1);
    server.send_without_drain(did_change(&uri, &corrected, 2));
    server.send_without_drain(pull(4, &uri));
    assert_eq!(
        response_with_id(server.output(), 4)["result"]["items"],
        json!([])
    );
}

#[test]
fn adopted_luau_lazy_reference_lenses_use_actual_function_value_origins() {
    let project = TempProject::new("adopted-native-reference-lenses");
    let dependency = r#"--!strict
export type Actor = { hp: number }
local function attack(amount: number): number
    return amount
end
local fake: typeof(attack) = function(amount)
    return amount + 1
end
local alias = attack
local function unrelated(): number
    return 0
end
local Actor = { move = attack }
local copied: typeof(Actor) = { move = fake }
return { attack = attack, fake = fake, alias = alias, Actor = Actor, copied = copied }
"#;
    let source = r#"--!strict
local dep = require("./dep")
local actor: dep.Actor = { hp = 1 }
local marker = "🧪"
return dep.attack(1) + dep.fake(2) + dep.alias(3) + dep.Actor.move(4) + dep.copied.move(actor.hp)
"#
    .replace('\n', "\r\n");
    project.write("tua.toml", CONFIG);
    project.write("src/dep.tua", dependency);
    project.write("src/main.luau", &source);
    let dep_uri = project.uri_for("src/dep.tua");
    let uri = project.uri_for("src/main.luau");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&dep_uri, dependency));
    server.send_without_drain(code_lens_request(2, &dep_uri));
    assert_eq!(
        code_lens_names(code_lens_result(server.output(), 2)),
        vec!["Actor", "attack", "fake"]
    );
    let attack = code_lens_with_name(server.output(), 2, "attack");
    let fake = code_lens_with_name(server.output(), 2, "fake");
    let alias = code_lens_with_name(server.output(), 2, "Actor");
    assert!(attack.get("command").is_none());
    assert_eq!(range_text(dependency, &attack["range"]), "attack");
    server.send_without_drain(code_lens_resolve_request(3, attack.clone()));
    server.send_without_drain(references_request(
        4,
        &dep_uri,
        dependency,
        "attack(amount",
        0,
        false,
    ));
    server.send_without_drain(code_lens_resolve_request(5, fake));
    server.send_without_drain(code_lens_resolve_request(6, alias));
    for (id, expected) in [
        (3, vec!["attack", "alias", "move"]),
        (5, vec!["fake", "move"]),
    ] {
        let reply = response_with_id(server.output(), id);
        let locations = reply["result"]["command"]["arguments"][1]
            .as_array()
            .unwrap_or_else(|| panic!("{reply}"));
        let actual = locations
            .iter()
            .filter(|location| location["uri"] == uri)
            .map(|location| range_text(&source, &location["range"]))
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
        assert_eq!(
            reply["result"]["command"]["command"],
            "tua.hover.references"
        );
    }
    assert_eq!(
        response_with_id(server.output(), 3)["result"]["command"]["arguments"][1],
        response_with_id(server.output(), 4)["result"]
    );
    assert_eq!(
        response_with_id(server.output(), 6)["result"]["command"]["title"],
        "1 reference"
    );
    let changed = dependency.replace("{ move = fake }", "{ move = attack }");
    server.send_without_drain(did_change(&dep_uri, &changed, 2));
    server.send_without_drain(code_lens_resolve_request(7, attack));
    assert_eq!(
        response_with_id(server.output(), 7)["error"]["code"],
        -32801
    );
    server.send_without_drain(code_lens_request(8, &dep_uri));
    let attack = code_lens_with_name(server.output(), 8, "attack");
    server.send_without_drain(code_lens_resolve_request(9, attack));
    let reply = response_with_id(server.output(), 9);
    let locations = reply["result"]["command"]["arguments"][1]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(
        locations
            .iter()
            .filter(|location| location["uri"] == uri)
            .map(|location| range_text(&source, &location["range"]))
            .collect::<Vec<_>>(),
        vec!["attack", "alias", "move", "move"]
    );
}

#[test]
fn adopted_luau_completion_metadata_and_resolve_use_actual_upstream_entries() {
    let project = TempProject::new("adopted-native-completion-details");
    let source = r#"--!strict
local actor = {hp = 12, ["attack-miss"] = function(n: number): number
    return n
end}
local marker = "🧪"
local result = actor.
local function choose(action: "enemy/attack" | "rest") end
choose("enemy")
--- Registers a callback.
--- Invocation is deferred until update.
local function register(cb: (number) -> ()) end
register()
"#
    .replace('\n', "\r\n");
    project.write("tua.toml", CONFIG);
    project.write("src/main.tua", &source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    let mut init = initialize_with_pull_diagnostics(1, project.uri(), true);
    init["params"]["capabilities"]["textDocument"]["completion"]["completionItem"]
        ["snippetSupport"] = json!(true);
    server.send_without_drain(init);
    server.send_without_drain(did_open(&uri, &source));
    server.send_without_drain(completion_request(2, &uri, &source, "actor."));
    let items = native_items(server.output(), 2);
    let property = items.iter().find(|item| item["label"] == "hp").unwrap();
    assert_eq!(property["detail"], "number");
    assert_eq!(property["kind"], 5);
    let attack = items
        .iter()
        .find(|item| item["label"] == "attack-miss")
        .unwrap();
    assert_eq!(attack["kind"], 3);
    assert_eq!(attack["insertTextFormat"], 2);
    assert_eq!(attack["textEdit"]["newText"], "[\"attack-miss\"]($0)");
    assert_eq!(range_text(&source, &attack["textEdit"]["range"]), ".");
    server.send_without_drain(completion_request(3, &uri, &source, "choose(\"enemy"));
    let item = native_items(server.output(), 3)
        .iter()
        .find(|item| item["label"] == "enemy/attack")
        .unwrap();
    assert_eq!(item["textEdit"]["newText"], "\"enemy/attack\"");
    assert_eq!(range_text(&source, &item["textEdit"]["range"]), "\"enemy\"");
    server.send_without_drain(completion_request(4, &uri, &source, "\r\nregister("));
    let items = native_items(server.output(), 4);
    let generated = items
        .iter()
        .find(|item| item["label"] == "function (anonymous autofilled)")
        .unwrap();
    assert_eq!(generated["kind"], 3);
    assert!(generated["insertText"]
        .as_str()
        .unwrap()
        .starts_with("function("));
    let register = items
        .iter()
        .find(|item| item["label"] == "register")
        .unwrap()
        .clone();
    let print = items
        .iter()
        .find(|item| item["label"] == "print")
        .unwrap()
        .clone();
    server.send_without_drain(completion_resolve_request(5, register.clone()));
    let resolved = &response_with_id(server.output(), 5)["result"];
    assert_eq!(
        resolved["documentation"]["value"],
        "Registers a callback.\nInvocation is deferred until update."
    );
    assert_eq!(resolved["insertText"], register["insertText"]);
    assert_eq!(resolved["sortText"], register["sortText"]);
    server.send_without_drain(completion_resolve_request(6, print));
    let resolved = &response_with_id(server.output(), 6)["result"];
    assert!(resolved["documentation"]["value"].is_string());
    server.send_without_drain(did_change(
        &uri,
        &source.replace("deferred", "scheduled"),
        2,
    ));
    server.send_without_drain(completion_resolve_request(7, register));
    assert_eq!(
        response_with_id(server.output(), 7)["error"]["code"],
        -32801
    );
    let provider =
        &response_with_id(server.output(), 1)["result"]["capabilities"]["completionProvider"];
    assert_eq!(provider["resolveProvider"], true);
    assert_eq!(
        provider["triggerCharacters"],
        json!([".", ":", "\"", "'", "@", "/"])
    );
}

#[test]
fn adopted_luau_type_completion_inserts_a_checked_erased_import() {
    let project = TempProject::new("adopted-checked-type-completion");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/types.d.luau",
        r#"export type Player = { name: string }
local function interface(): { Player: Player }
    error("analysis-only")
end
return interface()
"#,
    );
    project.write(
        "src/wrong.d.tua",
        "export type PlayerState = { hp: number }\nreturn { PlayerState = false }\n",
    );
    project.write("src/domain.luau",
        "local function PlayerFactory()\n  return {}\nend\nreturn { PlayerFactory = PlayerFactory }\n");
    let main = "--!strict\r\nlocal player: Pla = { name = \"Ada\" }\r\nlocal value = Pla\r\nreturn player\r\n";
    project.write("src/main.tua", main);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, main));
    server.send(completion_request(2, &uri, main, "player: Pla"));
    let item = completion_with_label(server.output(), 2, "Player");
    assert_eq!(range_text(main, &item["textEdit"]["range"]), "Pla");
    assert_eq!(item["textEdit"]["newText"], "Player");
    let labels = completion_labels(server.output(), 2);
    assert!(
        !labels.contains(&"PlayerState") && !labels.contains(&"PlayerFactory"),
        "{labels:?}"
    );
    server.send(completion_resolve_request(3, item.clone()));
    let edit = &response_with_id(server.output(), 3)["result"]["additionalTextEdits"][0];
    assert_eq!(edit["range"]["start"], json!({"line": 1, "character": 0}));
    assert_eq!(edit["range"]["end"], edit["range"]["start"]);
    assert_eq!(
        edit["newText"],
        "type Player = index<typeof(require(\"./types\")), \"Player\">\r\n"
    );

    let inserted = edit["newText"].as_str().unwrap().to_owned();
    server.send(completion_request(4, &uri, main, "value = Pla"));
    assert!(!completion_labels(server.output(), 4).contains(&"Player"));
    let updated = format!(
        "--!strict\r\n{}local player: Player = {{ name = \"Ada\" }}\r\nreturn player\r\n",
        inserted,
    );
    server.send(did_change(&uri, &updated, 2));
    server.send(pull(5, &uri));
    assert!(document_diagnostic_items(server.output(), 5).is_empty());
    server.send(completion_resolve_request(6, item));
    assert_eq!(
        response_with_id(server.output(), 6)["error"]["code"],
        -32801
    );

    let reexport = r#"export type Hero = index<typeof(require("./types")), "Player">
local function interface(): { Hero: Hero }
    error("analysis-only")
end
return interface()
"#;
    project.write("src/api.d.tua", reexport);
    let api_uri = project.uri_for("src/api.d.tua");
    server.send(did_open(&api_uri, reexport));
    let next = "local hero: Her = { name = \"Ada\" }\nreturn hero\n";
    server.send(did_change(&uri, next, 3));
    server.send(completion_request(7, &uri, next, "hero: Her"));
    let hero = completion_with_label(server.output(), 7, "Hero");
    assert_eq!(hero["data"]["sourceModule"], "./api");
    assert_eq!(
        hero["additionalTextEdits"][0]["newText"],
        "type Hero = index<typeof(require(\"./api\")), \"Hero\">\n"
    );
}

#[test]
fn adopted_luau_type_only_autoimport_uses_checked_export_contract_not_guessed_shape() {
    let project = TempProject::new("adopted-native-type-import");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/types.d.luau",
        r#"--!strict
export type Node = {id: number, peer: Node?}
type TypeExports = {Node: Node}
local function declaration(): TypeExports
    error("analysis-only")
end
return declaration()
"#,
    );
    project.write(
        "src/wrong.d.tua",
        r#"export type Node = {id: number}
return {Node = {id = "not-the-exported-type"}}
"#,
    );
    project.write(
        "src/cycle.d.tua",
        r#"type Main = typeof(require("./main"))
export type Node = {id: number}
type TypeExports = {Node: Node}
local function declaration(): TypeExports
    error("analysis-only")
end
return declaration()
"#,
    );
    let source = "--!strict\r\n--- Local docs.\r\nlocal node: Node = {id = 7}\r\nreturn node\r\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    let request = |id, source: &str, name: &str| {
        json!({"jsonrpc":"2.0","id":id,"method":"textDocument/codeAction","params":{
            "textDocument":{"uri":uri},
            "range":{"start":lsp_position_with_offset(source,name,0),"end":lsp_position_with_offset(source,name,name.len())},
            "context":{"diagnostics":[],"only":["quickfix"]}
        }})
    };
    server.send_without_drain(request(2, source, "Node"));
    let reply = response_with_id(server.output(), 2);
    let imports = reply["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .iter()
        .filter(|action| {
            action["title"]
                .as_str()
                .is_some_and(|title| title.starts_with("Import type "))
        })
        .collect::<Vec<_>>();
    assert_eq!(imports.len(), 1, "{reply}");
    assert_eq!(imports[0]["title"], "Import type 'Node' from ./types");
    let edit = &imports[0]["edit"]["changes"][uri.as_str()][0];
    assert_eq!(edit["range"]["start"], json!({"line":1,"character":0}));
    assert_eq!(edit["range"]["end"], edit["range"]["start"]);
    let inserted = "type Node = index<typeof(require(\"./types\")), \"Node\">\r\n";
    assert_eq!(edit["newText"], inserted);
    let changed = source.replacen("--!strict\r\n", &format!("--!strict\r\n{inserted}"), 1);
    server.send_without_drain(did_change(&uri, &changed, 2));
    server.send_without_drain(pull(3, &uri));
    let reply = response_with_id(server.output(), 3);
    assert!(
        !reply["result"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["message"]
                .as_str()
                .is_some_and(|msg| msg.contains("Unknown type") || msg.contains("TypeError"))),
        "{reply}"
    );
    server.send_without_drain(request(4, &changed, "Node"));
    let reply = response_with_id(server.output(), 4);
    assert!(!reply["result"]
        .as_array()
        .unwrap()
        .iter()
        .any(|action| action["title"]
            .as_str()
            .is_some_and(|title| title.starts_with("Import type "))));
}

#[test]
fn adopted_luau_erased_type_import_preserves_generic_array_and_iterator_precision() {
    let project = TempProject::new("adopted-native-late-generic-bounds");
    let dependency = r#"--!strict
export type Meteor = {x: number, label: string}
type TypeExports = {Meteor: Meteor}
local function declaration(): TypeExports
    error("analysis-only")
end
return declaration()
"#;
    let source = r#"--!strict
type Meteor = index<typeof(require("./types")), "Meteor">
local values: {Meteor} = {}
local function first<T>(items: {T}): T
    return items[1]
end
local selected = first(values)
local x: number = selected.x
for _, item in ipairs(values) do
    local observed: number = item.x
end
return selected
"#;
    project.write("tua.toml", CONFIG);
    project.write("src/types.d.luau", dependency);
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let dep_uri = project.uri_for("src/types.d.luau");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(did_open(&dep_uri, dependency));
    server.send_without_drain(hover_after(2, &uri, source, "selected."));
    assert_native_hover(server.output(), 2, "number");
    server.send_without_drain(completion_request(3, &uri, source, "selected."));
    let items = native_items(server.output(), 3);
    assert!(items
        .iter()
        .any(|item| item["label"] == "x" && item["detail"] == "number"));
    assert!(items
        .iter()
        .any(|item| item["label"] == "label" && item["detail"] == "string"));
    server.send_without_drain(hover_after(4, &uri, source, "item."));
    assert_native_hover(server.output(), 4, "number");
    server.send_without_drain(pull(5, &uri));
    let reply = response_with_id(server.output(), 5);
    assert!(
        !reply["result"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["severity"] == 1),
        "{reply}"
    );
    let changed = dependency.replace("x: number", "x: string");
    server.send_without_drain(did_change(&dep_uri, &changed, 2));
    server.send_without_drain(hover_after(6, &uri, source, "selected."));
    assert_native_hover(server.output(), 6, "string");
    server.send_without_drain(pull(7, &uri));
    let reply = response_with_id(server.output(), 7);
    let errors = reply["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["severity"] == 1)
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 2, "{reply}");
    assert!(
        errors.iter().all(|item| item["message"]
            .as_str()
            .is_some_and(|message| message.contains("string") && message.contains("number"))),
        "{reply}"
    );
}

#[test]
fn adopted_luau_require_paths_use_actual_native_context_and_confined_resolver() {
    let project = TempProject::new("adopted-native-require-paths");
    project.write("tua.toml", CONFIG);
    project.write(".luaurc", r#"{"aliases":{"Data":"./src/data"}}"#);
    project.write("src/player.tua", "return {hp = 7}\n");
    project.write("src/data/stats.luau", "return {score = 7}\n");
    project.write(
        "src/contracts.d.luau",
        "export type Actor = {hp: number}\nreturn {}\n",
    );
    let source = "local player = require(\"./\")\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(completion_request(2, &uri, source, "require(\"./"));
    let items = native_items(server.output(), 2);
    assert!(items.iter().any(|item| item["label"] == "./player"));
    assert!(items.iter().any(|item| item["label"] == "./data/stats"));
    assert!(!items
        .iter()
        .any(|item| item["label"] == "./contracts" || item["label"] == "./main"));
    let typed = "type Actor = typeof(require(\"./\"))\n";
    server.send_without_drain(did_change(&uri, typed, 2));
    server.send_without_drain(completion_request(3, &uri, typed, "require(\"./"));
    let items = native_items(server.output(), 3);
    assert!(items.iter().any(|item| item["label"] == "./contracts"));
    let alias = "local stats = require(\"@data/\")\n";
    server.send_without_drain(did_change(&uri, alias, 3));
    server.send_without_drain(completion_request(4, &uri, alias, "require(\"@data/"));
    let items = native_items(server.output(), 4);
    assert!(items.iter().any(|item| item["label"] == "@Data/stats"));
    let empty = "local dep = require(\"\")\n";
    server.send_without_drain(did_change(&uri, empty, 4));
    server.send_without_drain(completion_request(5, &uri, empty, "require(\""));
    let items = native_items(server.output(), 5);
    assert!(items.iter().any(|item| item["label"] == "player"));
    let broken = "local dep = require(\"./p\n";
    server.send_without_drain(did_change(&uri, broken, 5));
    server.send_without_drain(completion_request(6, &uri, broken, "require(\"./p"));
    let items = native_items(server.output(), 6);
    let player = items
        .iter()
        .find(|item| item["label"] == "./player")
        .unwrap();
    assert_eq!(player["textEdit"]["newText"], "\"./player\"");
    assert_eq!(range_text(broken, &player["textEdit"]["range"]), "\"./p");
    let shadow =
        "local require = function(path: string) return {} end\nlocal dep = require(\"./\")\n";
    server.send_without_drain(did_change(&uri, shadow, 6));
    server.send_without_drain(completion_request(7, &uri, shadow, "require(\"./"));
    assert!(!native_items(server.output(), 7)
        .iter()
        .any(|item| item["label"] == "./player"));
}

#[test]
fn adopted_luau_coalesces_diagnostics_on_retained_worker_and_discards_old_actual_result() {
    let project = TempProject::new("adopted-native-diagnostic-coalesce");
    project.write("tua.toml", CONFIG);
    let initial = "local value: number = 7\nreturn value\n";
    let invalid = "local old: number = \"wrong\"\nreturn old\n";
    let restored = "local fresh: number = 9\nreturn fresh\n";
    project.write("src/main.tua", initial);
    let uri = project.uri_for("src/main.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_root(1, project.uri()));
    server.handle_message(did_open(&uri, initial));
    server.handle_message(did_change(&uri, invalid, 2));
    let due = server.next_slow_diagnostics_due().unwrap();
    assert!(due <= Instant::now() + Duration::from_millis(10));
    let (pending_uri, pending) = server.take_next_due_slow_diagnostic(due).unwrap();
    assert_eq!(pending_uri, uri);
    assert_eq!(pending.version, Some(2));
    // Compute the actual upstream diagnostic for the old captured revision,
    // then simulate the worker result arriving after a newer edit.
    let tokens = super::super::scheduler::RequestCancellation::new(true);
    let result = server.adopted_diagnostic_response(
        &json!({"params":{"textDocument":{"uri":uri}}}),
        &tokens,
        false,
    );
    let old = result["result"].as_array().unwrap().clone();
    assert!(old.iter().any(|item| item["code"] == "TL1100"), "{old:?}");
    server.handle_message(did_change(&uri, restored, 3));
    assert!(server.finish_slow_diagnostics(&uri, pending, old).is_none());
    let due = server.next_slow_diagnostics_due().unwrap();
    assert!(due <= Instant::now() + Duration::from_millis(10));
    let (_, current) = server.take_next_due_slow_diagnostic(due).unwrap();
    assert_eq!(current.version, Some(3));
    let result = server.adopted_diagnostic_response(
        &json!({"params":{"textDocument":{"uri":uri}}}),
        &tokens,
        false,
    );
    let diagnostics = result["result"].as_array().unwrap().clone();
    assert!(!diagnostics.iter().any(|item| item["code"] == "TL1100"));
    assert_eq!(server.analysis.cache_stats().type_environment_misses, 0);
}

#[test]
fn adopted_luau_jit_guidance_tracks_live_source_and_editor_configuration() {
    let project = TempProject::new("adopted-jit-guidance");
    project.write("tua.toml", CONFIG);
    let source = "local data = { 0 }\nfor key = 1, 3 do\n  data[key] = key\nend\nreturn data\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let edited = source.replace("data[key]", "data[1]");
    let mut server = TestServer::new();
    for message in [
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        pull(2, &uri),
        did_change_configuration(json!({"jit":{"enabled":true}})),
        pull(3, &uri),
        pull(4, &uri),
        did_change(&uri, &edited, 2),
        pull(5, &uri),
        did_change(&uri, source, 3),
        pull(6, &uri),
        did_change_configuration(json!({"jit":{"enabled":false}})),
        pull(7, &uri),
    ] {
        server.send_without_drain(message);
    }
    let hints = |id| {
        let response = response_with_id(server.output(), id);
        response["result"]["items"]
            .as_array()
            .unwrap_or_else(|| panic!("expected diagnostics: {response}"))
            .iter()
            .filter(|item| item["code"] == "TL4034")
            .cloned()
            .collect::<Vec<_>>()
    };
    for id in [2, 5, 7] {
        assert!(hints(id).is_empty(), "{:?}", hints(id));
    }
    for id in [3, 4, 6] {
        let diagnostics = hints(id);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(diagnostics[0]["severity"], 4);
        assert_eq!(
            diagnostics[0]["range"],
            json!({"start":{"line":2,"character":2},"end":{"line":2,"character":11}})
        );
    }
}

#[test]
fn adopted_document_guidance_uses_checked_declarations_after_unsaved_provider_edits() {
    let project = TempProject::new("adopted-deprecated-api");
    project.write("tua.toml", CONFIG);
    let provider = r#"---@return number
---@nodiscard
---@deprecated use replacement
local function old()
  return 1
end

---@return number
local function replacement()
  return 2
end

---@return string
local function incompatible()
  return "different result type"
end

return {
  old = old,
  replacement = replacement,
  incompatible = incompatible,
}
"#;
    let source = "local Api = require(\"./api\")\nApi.old()\nreturn Api.old()\n";
    project.write("src/api.lua", provider);
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let dep = project.uri_for("src/api.lua");
    let mut server = TestServer::new();
    for message in [
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        did_open(&dep, provider),
        pull(2, &uri),
        hover_after(3, &uri, source, "\nApi.ol"),
        completion_request(4, &uri, source, "\nApi."),
        semantic_tokens_request(5, &uri),
        code_action_request(9, &uri, 1, 4, 1, 7, vec![]),
        did_change(&dep, &provider.replace("use replacement", "use updated"), 2),
        hover_after(6, &uri, source, "\nApi.ol"),
        did_change(
            &dep,
            &provider.replace("---@deprecated use replacement\n", ""),
            3,
        ),
        pull(7, &uri),
        hover_after(8, &uri, source, "\nApi.ol"),
        did_change(
            &dep,
            &provider.replace("use replacement", "use incompatible"),
            4,
        ),
        code_action_request(10, &uri, 1, 4, 1, 7, vec![]),
    ] {
        server.send_without_drain(message);
    }
    let codes = |id| {
        let reply = response_with_id(server.output(), id);
        reply["result"]["items"]
            .as_array()
            .unwrap_or_else(|| panic!("expected diagnostics: {reply}"))
            .iter()
            .filter_map(|item| item["code"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(2).iter().filter(|code| *code == "TL4056").count(), 2);
    assert_eq!(codes(2).iter().filter(|code| *code == "TL4068").count(), 1);
    assert_native_hover(server.output(), 3, "**Deprecated.** use replacement");
    let offered = native_items(server.output(), 4)
        .iter()
        .find(|item| item["label"] == "old")
        .unwrap();
    assert_eq!(offered["tags"], json!([1]));
    assert!(offered["detail"].as_str().unwrap().contains("number"));
    let tokens = semantic_token_data(&response_with_id(server.output(), 5)["result"]);
    assert_eq!(
        tokens
            .as_chunks::<5>()
            .0
            .iter()
            .filter(|token| token[4].as_u64().unwrap() & (1 << 2) != 0)
            .count(),
        2
    );
    assert_native_hover(server.output(), 6, "**Deprecated.** use updated");
    assert!(!codes(7).contains(&"TL4056".to_owned()));
    assert!(codes(7).contains(&"TL4068".to_owned()));
    let hover = response_with_id(server.output(), 8)["result"]["contents"]["value"]
        .as_str()
        .unwrap();
    assert!(
        hover.contains("number") && !hover.contains("Deprecated"),
        "{hover}"
    );
    let qualified = response_with_id(server.output(), 9);
    let actions = qualified["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{qualified}"));
    let capture = actions
        .iter()
        .find(|action| action["title"] == "Capture the function result")
        .unwrap();
    assert_eq!(
        capture["edit"]["changes"][uri.as_str()][0],
        json!({
            "range": {"start":{"line":1,"character":0},"end":{"line":1,"character":0}},
            "newText":"local result = "
        })
    );
    let replace = actions
        .iter()
        .find(|action| action["title"] == "Use 'replacement'")
        .unwrap();
    assert_eq!(
        replace["edit"]["changes"][uri.as_str()][0],
        json!({
            "range": {"start":{"line":1,"character":4},"end":{"line":1,"character":7}},
            "newText":"replacement"
        })
    );
    let rejected = response_with_id(server.output(), 10);
    assert!(rejected["result"]
        .as_array()
        .unwrap_or_else(|| panic!("{rejected}"))
        .iter()
        .all(|action| action["title"] != "Use 'incompatible'"));
}

#[test]
fn adopted_luau_completion_memo_is_exact_and_invalidates_on_dependency_edit() {
    let project = TempProject::new("adopted-completion-memo");
    project.write("tua.toml", CONFIG);
    project.write("src/player.tua", "return { hp = 1, old = true }\n");
    let source =
        "local player = require(\"./player\")\nlocal hp = player.hp\nlocal other = player.hp\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let dependency = project.uri_for("src/player.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.handle_message(did_open(&uri, source));
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let fresh = |scheduler: &mut RequestScheduler, server: &mut LspServer, request: Value| {
        assert!(scheduler.dispatch(server, request, Some(1)).is_empty());
        let ServerEvent::RequestFinished(result) =
            event_rx.recv_timeout(Duration::from_secs(10)).unwrap()
        else {
            panic!("expected actual native completion");
        };
        scheduler.finish(server, *result)
    };

    let initial = fresh(
        &mut scheduler,
        &mut server,
        completion_request(2, &uri, source, "local hp = player."),
    );
    let initial_result = response_with_id(&initial, 2)["result"].clone();
    assert!(native_items(&initial, 2)
        .iter()
        .any(|item| item["label"] == "old"));
    assert_eq!(
        serde_json::to_value(scheduler.native_completion_cache_stats()).unwrap()["entries"],
        1
    );

    let repeated = scheduler.dispatch(
        &mut server,
        completion_request(3, &uri, source, "local hp = player."),
        Some(1),
    );
    assert_eq!(response_with_id(&repeated, 3)["result"], initial_result);
    assert_eq!(
        serde_json::to_value(scheduler.native_completion_cache_stats()).unwrap()["hits"],
        1
    );

    // A distinct cursor goes through the actual upstream completion again.
    let varied = fresh(
        &mut scheduler,
        &mut server,
        completion_request(4, &uri, source, "local other = player."),
    );
    assert!(native_items(&varied, 4)
        .iter()
        .any(|item| item["label"] == "old"));
    assert_eq!(
        serde_json::to_value(scheduler.native_completion_cache_stats()).unwrap()["entries"],
        2
    );

    server.handle_message(did_open(
        &dependency,
        "return { hp = \"full\", fresh = true }\n",
    ));
    scheduler.cancel_stale_native_requests(server.analysis.revision());
    assert_eq!(
        serde_json::to_value(scheduler.native_completion_cache_stats()).unwrap()["entries"],
        0
    );
    let edited = fresh(
        &mut scheduler,
        &mut server,
        completion_request(5, &uri, source, "local hp = player."),
    );
    assert!(native_items(&edited, 5)
        .iter()
        .any(|item| item["label"] == "hp" && item["detail"] == "string"));
    assert!(native_items(&edited, 5)
        .iter()
        .any(|item| item["label"] == "fresh"));
    assert!(!native_items(&edited, 5)
        .iter()
        .any(|item| item["label"] == "old"));
    let edited_repeat = scheduler.dispatch(
        &mut server,
        completion_request(6, &uri, source, "local hp = player."),
        Some(1),
    );
    assert_eq!(
        response_with_id(&edited_repeat, 6)["result"],
        response_with_id(&edited, 5)["result"]
    );

    // Presentation policy is part of identity even without a source edit.
    server.client_completion_snippets = !server.client_completion_snippets;
    let _ = fresh(
        &mut scheduler,
        &mut server,
        completion_request(7, &uri, source, "local hp = player."),
    );
    assert_eq!(
        serde_json::to_value(scheduler.native_completion_cache_stats()).unwrap()["hits"],
        2
    );

    let request = completion_request(8, &uri, source, "local other = player.");
    assert!(scheduler.dispatch(&mut server, request, Some(1)).is_empty());
    assert_eq!(
        response_with_id(&scheduler.cancel(&json!(8)), 8)["error"]["code"],
        -32800
    );
    let ServerEvent::RequestFinished(cancelled) =
        event_rx.recv_timeout(Duration::from_secs(10)).unwrap()
    else {
        panic!("cancelled native worker");
    };
    assert!(scheduler.finish(&mut server, *cancelled).is_empty());
    assert_eq!(
        serde_json::to_value(scheduler.native_completion_cache_stats()).unwrap()["entries"],
        1
    );
}

#[test]
fn adopted_luau_hover_names_exact_reexported_and_shadowed_member_with_utf16_range() {
    let project = TempProject::new("adopted-hover-label");
    project.write("tua.toml", CONFIG);
    project.write(
        "src/dep.tua",
        "return { create = function(value: number): number\n  return value\nend }\n",
    );
    project.write("src/relay.luau", "return require(\"./dep\")\n");
    let source = "local relay = require(\"./relay\")\nlocal mark = \"🧪\"; local observed = relay.create(1)\nlocal function shadow(relay: { create: (string) -> string })\n  return relay.create(\"text\")\nend\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        hover_after(2, &uri, source, "local observed = relay.cre"),
        hover_after(3, &uri, source, "return relay.cre"),
    ]);
    let imported = &response_with_id(&output, 2)["result"];
    let shadowed = &response_with_id(&output, 3)["result"];
    assert!(
        imported["contents"]["value"]
            .as_str()
            .is_some_and(|label| label.contains("create:")
                && label.contains("number")
                && !label.contains("string")),
        "{imported}"
    );
    assert!(
        shadowed["contents"]["value"]
            .as_str()
            .is_some_and(|label| label.contains("create:")
                && label.contains("string")
                && !label.contains("number")),
        "{shadowed}"
    );
    let line = source.lines().nth(1).unwrap();
    let start = line[..line.find("create").unwrap()].encode_utf16().count();
    assert_eq!(
        imported["range"],
        json!({
            "start":{"line":1,"character":start},
            "end":{"line":1,"character":start + "create".len()}
        })
    );
}

#[test]
fn adopted_luau_inlay_coordinates_preserve_unicode_and_crlf_in_dense_document() {
    let project = TempProject::new("adopted-inlay-coordinates");
    project.write("tua.toml", CONFIG);
    let source = "local mark = \"🧪\"; local health = 1\r\nlocal score = health\r\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&uri, source),
        json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlayHint","params":{
            "textDocument":{"uri":uri},
            "range":{"start":{"line":0,"character":0},"end":{"line":2,"character":0}}
        }}),
    ]);
    let hints = response_with_id(&output, 2)["result"].as_array().unwrap();
    let first_line = source.split('\n').next().unwrap();
    let health_end = first_line[..first_line.find("health").unwrap() + "health".len()]
        .encode_utf16()
        .count();
    assert!(
        hints.iter().any(|hint| {
            hint["label"] == ": number"
                && hint["kind"] == 1
                && hint["position"] == json!({"line":0,"character":health_end})
        }),
        "{hints:?}"
    );
    assert!(
        hints.iter().any(|hint| {
            hint["label"] == ": number"
                && hint["position"] == json!({"line":1,"character":"local score".len()})
        }),
        "{hints:?}"
    );
}

#[test]
fn adopted_stock_paired_runtime_has_authored_inlay_hints() {
    let project = TempProject::new("adopted-paired-runtime-inlay");
    project.write("tua.toml", CONFIG);
    let runtime = r#"---@param score number
---@return number
local function boost(score)
  return score + 2
end

local score = boost(4)
return { score = score }
"#;
    project.write("src/helper.lua", runtime);
    project.write(
        "src/helper.d.luau",
        "local score: number = 0\nreturn { score = score }\n",
    );
    let source = "local helper = require(\"./helper\")\nlocal score = helper.score\n";
    project.write("src/main.luau", source);
    let lua = project.uri_for("src/helper.lua");
    let main = project.uri_for("src/main.luau");
    let config = project.uri_for("tua.toml");
    let edited = runtime.replace("boost(4)", "\"overlay\"");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&lua, runtime));
    server.send(did_open(&main, source));
    server.send(did_open(&config, CONFIG));
    server.send(inlay_hint_request(2, &lua, 6, 0, 7, 0));
    server.send(inlay_hint_request(3, &lua, 0, 0, 4, 0));
    server.send(inlay_hint_request(4, &config, 0, 0, 1, 0));
    server.send(hover_request(5, &main, source, "helper.score"));
    server.send(did_change(&lua, &edited, 2));
    server.send(inlay_hint_request(6, &lua, 6, 0, 7, 0));
    server.send(hover_request(7, &main, source, "helper.score"));

    assert_eq!(
        response_with_id(server.output(), 2)["result"],
        json!([
            {"position":{"line":6,"character":11},"label":": number","kind":1},
            {"position":{"line":6,"character":20},"label":"score:","kind":2,"paddingRight":true},
        ])
    );
    assert_eq!(response_with_id(server.output(), 3)["result"], json!([]));
    assert_eq!(response_with_id(server.output(), 4)["result"], json!([]));
    assert_eq!(
        response_with_id(server.output(), 6)["result"],
        json!([
            {"position":{"line":6,"character":11},"label":": string","kind":1},
        ])
    );
    assert_hover_contains(server.output(), 5, "number");
    assert_hover_contains(server.output(), 7, "number");
    assert_eq!(
        std::fs::read_to_string(project.path.join("src/helper.lua")).unwrap(),
        runtime
    );
}

#[test]
fn adopted_stock_luajit_interfaces_keep_exact_literal_hints() {
    let top_level = "goto ready\r\n::ready::\r\n";
    let function = concat!(
        "local function step()\r\n",
        "  goto ready\r\n",
        "  ::ready::\r\n",
        "end\r\n",
        "step()\r\n",
    );
    for (control_flow, declaration) in [
        (top_level, Some("return { health = 5 }\n")),
        (top_level, None),
        (function, None),
    ] {
        let project = TempProject::new("adopted-luajit-inlay");
        project.write("tua.toml", CONFIG);
        let runtime = format!(
            "local mark = \"🧪\"; local health = 5\r\nlocal changed = 10\r\n{control_flow}changed = mark\r\nreturn {{ health = health }}\r\n"
        );
        project.write("src/helper.lua", &runtime);
        if let Some(source) = declaration {
            project.write("src/helper.d.luau", source);
        }
        let uri = project.uri_for("src/helper.lua");
        let end = runtime.lines().count();
        let hints = run_messages(vec![
            initialize_with_root(1, project.uri()),
            did_open(&uri, &runtime),
            inlay_hint_request(2, &uri, 0, 0, end, 0),
            inlay_hint_request(3, &uri, 1, 0, end, 0),
        ]);
        assert_eq!(
            response_with_id(&hints, 2)["result"],
            json!([
                {"position": lsp_position_after(&runtime, "local mark"), "label": ": string", "kind": 1},
                {"position": lsp_position_after(&runtime, "local health"), "label": ": number", "kind": 1},
            ])
        );
        assert_eq!(response_with_id(&hints, 3)["result"], json!([]));
    }
}

#[test]
fn adopted_luau_inlay_memo_accepts_lints_and_refreshes_imported_types() {
    let project = TempProject::new("adopted-inlay-memo");
    project.write("tua.toml", CONFIG);
    project.write("src/dep.tua", "return { hp = 1 }\n");
    project.write("src/unused.tua", "return {}\n");
    let source = concat!(
        "local dep = require(\"./dep\")\r\n",
        "local mark = \"🧪\"; local health = dep.hp\r\n",
        "local unused = require(\"./unused\")\r\n",
    );
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let dependency = project.uri_for("src/dep.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.handle_message(did_open(&uri, source));
    let diagnostics = server
        .handle_message(text_document_diagnostic_request(20, &uri))
        .unwrap();
    let items = response_with_id(&diagnostics, 20)["result"]["items"]
        .as_array()
        .unwrap();
    assert!(items.iter().any(|item| item["code"] == "TL4054"));
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let request = |id, start, end| {
        json!({"jsonrpc":"2.0","id":id,"method":"textDocument/inlayHint","params":{
            "textDocument":{"uri":uri},
            "range":{"start":{"line":start,"character":0},"end":{"line":end,"character":0}}
        }})
    };
    let fresh = |scheduler: &mut RequestScheduler, server: &mut LspServer, message: Value| {
        let id = message["id"].as_u64().unwrap();
        assert!(scheduler.dispatch(server, message, Some(1)).is_empty());
        let ServerEvent::RequestFinished(result) =
            event_rx.recv_timeout(Duration::from_secs(10)).unwrap()
        else {
            panic!("expected native inlay worker");
        };
        response_with_id(&scheduler.finish(server, *result), id)["result"].clone()
    };
    let stats = |scheduler: &RequestScheduler| {
        serde_json::to_value(scheduler.native_inlay_cache_stats()).unwrap()
    };
    let health_end = source
        .lines()
        .nth(1)
        .unwrap()
        .split(" = dep.hp")
        .next()
        .unwrap()
        .encode_utf16()
        .count();
    let has_hint = |items: &Value, label| {
        items.as_array().unwrap().iter().any(|hint| {
            hint["label"] == label && hint["position"] == json!({"line":1,"character":health_end})
        })
    };
    let initial = fresh(&mut scheduler, &mut server, request(2, 1, 2));
    assert!(has_hint(&initial, ": number"));
    let hit = scheduler.dispatch(&mut server, request(3, 1, 2), Some(1));
    assert_eq!(response_with_id(&hit, 3)["result"], initial);
    assert_eq!(stats(&scheduler)["hits"], 1);
    let other_range = fresh(&mut scheduler, &mut server, request(4, 0, 1));
    assert!(!has_hint(&other_range, ": number"));

    server.handle_message(did_open(&dependency, "return { hp = \"healthy\" }\n"));
    scheduler.cancel_stale_native_requests(server.analysis.revision());
    assert_eq!(stats(&scheduler)["entries"], 0);
    let updated = fresh(&mut scheduler, &mut server, request(5, 1, 2));
    assert!(has_hint(&updated, ": string"));

    server.handle_message(did_change(&dependency, "return { armor = 1 }\n", 2));
    scheduler.cancel_stale_native_requests(server.analysis.revision());
    let degraded = fresh(&mut scheduler, &mut server, request(6, 1, 2));
    assert!(!has_hint(&degraded, ": string"));
    assert_eq!(stats(&scheduler)["entries"], 0);
}

#[test]
fn adopted_luau_definition_memo_retains_only_qualified_authored_locations() {
    let project = TempProject::new("adopted-definition-memo");
    project.write("tua.toml", CONFIG);
    project.write("src/dep.tua", "return { hp = 1 }\n");
    let source = "local dep = require(\"./dep\")\nlocal value = dep.hp\nlocal plain = 17\n";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let dependency = project.uri_for("src/dep.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.handle_message(did_open(&uri, source));
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let fresh = |scheduler: &mut RequestScheduler, server: &mut LspServer, message: Value| {
        assert!(scheduler.dispatch(server, message, Some(1)).is_empty());
        let ServerEvent::RequestFinished(result) =
            event_rx.recv_timeout(Duration::from_secs(10)).unwrap()
        else {
            panic!("expected native definition worker");
        };
        scheduler.finish(server, *result)
    };
    let request = |id| definition_request(id, &uri, source, "dep.hp", 5);
    let initial = fresh(&mut scheduler, &mut server, request(2));
    let before = response_with_id(&initial, 2)["result"].clone();
    assert_eq!(before["uri"], dependency);
    assert_eq!(before["range"]["start"]["line"], 0);
    assert_eq!(
        serde_json::to_value(scheduler.native_definition_cache_stats()).unwrap()["entries"],
        1
    );
    let hit = scheduler.dispatch(&mut server, request(3), Some(1));
    assert_eq!(response_with_id(&hit, 3)["result"], before);
    assert_eq!(
        serde_json::to_value(scheduler.native_definition_cache_stats()).unwrap()["hits"],
        1
    );

    // A changed dependency location invalidates the presentation rather
    // than replaying a source coordinate owned by the previous revision.
    server.handle_message(did_open(&dependency, "-- moved\n\nreturn { hp = 1 }\n"));
    scheduler.cancel_stale_native_requests(server.analysis.revision());
    assert_eq!(
        serde_json::to_value(scheduler.native_definition_cache_stats()).unwrap()["entries"],
        0
    );
    let updated = fresh(&mut scheduler, &mut server, request(4));
    let after = &response_with_id(&updated, 4)["result"];
    assert_eq!(after["uri"], dependency);
    assert_eq!(after["range"]["start"]["line"], 2);
    assert_ne!(after, &before);
    let repeated = scheduler.dispatch(&mut server, request(5), Some(1));
    assert_eq!(response_with_id(&repeated, 5)["result"], *after);

    // A non-location answer never becomes a cached "complete definition".
    let absent = fresh(
        &mut scheduler,
        &mut server,
        definition_request(6, &uri, source, "= 17", 3),
    );
    let absent = response_with_id(&absent, 6);
    assert!(
        absent["result"].is_null() || absent.get("error").is_some(),
        "{absent}"
    );
    assert_eq!(
        serde_json::to_value(scheduler.native_definition_cache_stats()).unwrap()["entries"],
        1
    );
}
#[test]
fn explicit_loose_luau_uses_native_editor_facts_outside_an_adopted_project() {
    let temp = TempProject::new("loose-native-editor");
    temp.write("game/tua.toml", CONFIG);
    let source = "--!strict\nlocal record = {hp = 42}\nlocal actual = record.hp\nlocal wrong: string = actual\nreturn wrong\n";
    let changed = source.replace("hp = 42", "hp = \"ready\"");
    let uri = temp.uri_for("loose.luau");
    let neighbor = temp.uri_for("neighbor.luau");
    let isolated = temp.uri_for("isolated.luau");
    let importer = "--!strict\nlocal neighbor = require(\"./neighbor\")\nreturn neighbor.hp\n";
    temp.write("neighbor.luau", "return {hp = 9}\n");

    let mut server = TestServer::new();
    for message in [
        initialize_with_pull_diagnostics(1, temp.uri_for("game"), true),
        did_open(&uri, source),
        hover_after(2, &uri, source, "local actual = record.h"),
        completion_request(3, &uri, source, "local actual = record."),
        pull(4, &uri),
        json!({"jsonrpc":"2.0","id":5,"method":"textDocument/semanticTokens/full",
            "params":{"textDocument":{"uri":uri}}}),
        did_open(&neighbor, "return {hp = 9}\n"),
        did_open(&isolated, importer),
        pull(6, &isolated),
        did_change(&uri, &changed, 2),
        hover_after(7, &uri, &changed, "local actual = record.h"),
        pull(8, &uri),
        did_close(&uri),
    ] {
        server.send(message);
    }
    let output = server.output();

    assert_native_hover(output, 2, "number");
    assert!(native_items(output, 3)
        .iter()
        .any(|item| { item["label"] == "hp" && item["detail"] == "number" }));
    let diagnostics = response_with_id(output, 4)["result"]["items"]
        .as_array()
        .unwrap();
    assert!(diagnostics.iter().any(|item| item["code"] == "TL1100"));
    assert!(!response_with_id(output, 5)["result"]["data"]
        .as_array()
        .unwrap()
        .is_empty());
    let isolated_diagnostics = response_with_id(output, 6)["result"]["items"]
        .as_array()
        .unwrap();
    assert!(isolated_diagnostics.iter().any(|item| item["message"]
        .as_str()
        .is_some_and(|message| message.contains("./neighbor"))));
    assert_native_hover(output, 7, "string");
    assert_eq!(response_with_id(output, 8)["result"]["items"], json!([]));
}

#[test]
fn loose_luau_respects_adjacent_configuration_overlays_and_manifest_authority() {
    let temp = TempProject::new("loose-native-configuration");
    let uri = temp.uri_for("buffer.luau");
    let config = temp.uri_for(".luaurc");
    let manifest = temp.uri_for("tua.toml");
    let source = "local wrong: string = 42\nreturn wrong\n";
    let strict = r#"{"languageMode":"strict"}"#;
    let nocheck = r#"{"languageMode":"nocheck"}"#;
    temp.write(".luaurc", strict);

    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), true));
    server.send(did_open(&uri, source));
    server.send(pull(2, &uri));
    server.send(did_open(&config, nocheck));
    server.send(pull(3, &uri));
    server.send(did_close(&config));
    server.send(pull(4, &uri));
    temp.write(".luaurc", nocheck);
    server.send(watched_files_changed([(&config, 2)]));
    server.send(pull(5, &uri));
    temp.write("tua.toml", "source = \"src\"\n");
    server.send(watched_files_changed([(&manifest, 1)]));
    server.send(pull(6, &uri));
    temp.remove("tua.toml");
    server.send(watched_files_changed([(&manifest, 3)]));
    server.send(pull(7, &uri));

    for id in [2, 4] {
        let reply = response_with_id(server.output(), id);
        assert!(
            reply["result"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["code"] == "TL1100"),
            "{reply}"
        );
    }
    for id in [3, 5, 7] {
        assert_eq!(
            response_with_id(server.output(), id)["result"]["items"],
            json!([])
        );
    }
    let manifest_reply = response_with_id(server.output(), 6);
    assert!(!manifest_reply.to_string().contains("TL1100"));
    assert_eq!(
        std::fs::read_to_string(temp.path.join(".luaurc")).unwrap(),
        nocheck
    );
}
