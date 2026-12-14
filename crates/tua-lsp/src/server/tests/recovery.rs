#![cfg(feature = "luau-migration-spike")]

use super::*;

const AGENT_MODULE: &str = r#"export type Agent = {
  health: number,
  takeDamage: (self: Agent, amount: number) -> (),
}

local function takeDamage(self: Agent, amount: number)
  self.health -= amount
end

local function spawn(): Agent
  return { health = 100, takeDamage = takeDamage }
end

"#;

const AGENT_FACTORY: &str = r#"local Agents = require("./agent")

local function spawn(): Agents.Agent
  return Agents.spawn()
end

return { spawn = spawn }
"#;

#[test]
fn unclosed_comment_does_not_expose_following_text_as_code() {
    let project = TempProject::new("unclosed-comment-scope");
    let uri = &project.uri_for("main.luau");
    let source = "--[[ unfinished\nlocal invented = { secret = 99 }\nprint(invented.secret)\n";
    let output = run_messages(vec![
        did_open(uri, source),
        completion_request(2, uri, source, "invented."),
        definition_request(3, uri, source, "invented.secret", 0),
    ]);
    assert_completion_labels(&output, 2, []);
    assert!(response_with_id(&output, 3)["result"].is_null());
}

#[test]
fn incomplete_function_header_does_not_promote_body_local_to_top_level() {
    let project = TempProject::new("incomplete-function-scope");
    let uri = &project.uri_for("main.luau");
    let source = "local function broken(\n  local leaked = { secret = 99 }\nend\nlocal healthy = { hp = 1 }\nprint(leaked.secret)\nprint(healthy.hp)\n";
    let output = run_messages(vec![
        did_open(uri, source),
        completion_request(2, uri, source, "leaked."),
        definition_request(3, uri, source, "leaked.secret", 0),
    ]);
    assert_completion_labels(&output, 2, []);
    assert!(response_with_id(&output, 3)["result"].is_null());
}

#[test]
fn cold_malformed_line_keeps_later_completion_hover_and_signature() {
    let project = TempProject::new("cold-native-recovery");
    let prefix = "type Actor = { hp: number, name: string }\nlocal actor: Actor = { hp = 10, name = \"Ada\" }\n";
    let suffix = "local laterActor: Actor = actor\nlocal read = laterActor.hp\nlocal function damage(target: Actor, amount: number): number return target.hp - amount end\nlocal result = damage(laterActor, 2)\n";
    for (name, middle) in [
        ("unclosed-call", "local broken = damage(actor,\n"),
        ("unclosed-table", "local broken = { hp =\n"),
        ("stray-closer", "local broken = )\n"),
        ("broken-string", "local broken = \"unterminated\n"),
        ("incomplete-params", "local function unfinished(value: \n"),
    ] {
        let uri = project.uri_for(&format!("{name}.luau"));
        let source = format!("{prefix}{middle}{suffix}");
        let mut server = TestServer::new();
        server.send(initialize_with_root(1, project.uri()));
        server.send(did_open(&uri, &source));
        server.send(completion_request(2, &uri, &source, "laterActor."));
        server.send(hover_request(3, &uri, &source, "read ="));
        server.send(signature_help_request(
            4,
            &uri,
            &source,
            "damage(laterActor, ",
        ));
        let output = server.output();
        assert_completion_labels(output, 2, ["hp", "name"]);
        assert_hover_contains(output, 3, "read: number");
        let signature = &response_with_id(output, 4)["result"]["signatures"][0]["label"];
        assert!(
            signature
                .as_str()
                .is_some_and(|label| label == "(target: Actor, amount: number) -> number"),
            "{name}: {signature:?}"
        );
    }
}

#[test]
fn malformed_consumer_does_not_report_false_imported_self_mismatch() {
    let temp = TempProject::new("malformed-imported-self");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write(
        "src/agent.tua",
        &format!("{AGENT_MODULE}return {{ spawn = spawn }}\n"),
    );
    temp.write("src/factory.tua", AGENT_FACTORY);
    let valid =
        "local factory = require \"factory\"\nlocal agent = factory.spawn()\nagent:takeDamage(1)\n";
    let invalid = format!("local broken = (\n{valid}");
    temp.write("src/main.tua", &invalid);
    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, &invalid),
        text_document_diagnostic_request(2, &uri),
    ]);
    let malformed = response_with_id(&output, 2)["result"]["items"]
        .as_array()
        .unwrap();
    assert!(
        malformed.iter().any(|item| item["code"] == "TL0001"),
        "{malformed:?}"
    );
    assert!(
        !malformed.iter().any(|item| item["code"] == "TL1100"),
        "{malformed:?}"
    );
    let repaired = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, valid),
        text_document_diagnostic_request(3, &uri),
    ]);
    let repaired = response_with_id(&repaired, 3)["result"]["items"]
        .as_array()
        .unwrap();
    assert!(
        !repaired.iter().any(|item| item["code"] == "TL1100"),
        "{repaired:?}"
    );

    let wrong_argument = invalid.replace("takeDamage(1)", "takeDamage(\"bad\")");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, &wrong_argument),
        text_document_diagnostic_request(4, &uri),
    ]);
    let diagnostics = response_with_id(&output, 4)["result"]["items"]
        .as_array()
        .unwrap();
    assert!(
        diagnostics.iter().any(|item| {
            item["code"] == "TL1100"
                && item["message"].as_str().is_some_and(|message| {
                    message.contains("number")
                        && message.contains("string")
                        && !message.contains("self")
                })
        }),
        "{diagnostics:?}"
    );
}

#[test]
fn cold_invalid_provider_keeps_intact_exported_record_members() {
    let temp = TempProject::new("cold-invalid-provider-record");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let provider = format!("{AGENT_MODULE}local broken = (\nreturn {{ spawn = spawn }}\n");
    let service = "local factory = require \"factory\"\nlocal function current()\n  return factory.spawn()\nend\nreturn { current = current }\n";
    let main = "local service = require \"service\"\nlocal agent = service.current()\nlocal hp = agent.health\nagent:takeDamage(1)\n";
    temp.write("src/agent.tua", &provider);
    temp.write("src/factory.tua", AGENT_FACTORY);
    temp.write("src/service.tua", service);
    temp.write("src/main.tua", main);
    let provider_uri = temp.uri_for("src/agent.tua");
    let main_uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&provider_uri, &provider),
        did_open(&main_uri, main),
        completion_request(2, &main_uri, main, "agent."),
        hover_request(3, &main_uri, main, "agent ="),
        definition_request(4, &main_uri, main, "takeDamage(1)", 0),
        text_document_diagnostic_request(5, &provider_uri),
    ]);

    assert_completion_labels(&output, 2, ["takeDamage", "health"]);
    assert_hover_contains(&output, 3, "agent: Agent");
    assert_definition_text(&output, 4, &provider_uri, &provider, "takeDamage");
    let diagnostics = response_with_id(&output, 5)["result"]["items"]
        .as_array()
        .expect("provider diagnostics should be returned");
    assert!(diagnostics
        .iter()
        .any(|diagnostic| diagnostic["code"] == "TL0001"));
}

#[test]
fn semantic_features_survive_incomplete_field_chain_statement() {
    let project = TempProject::new("recovered-love-conf");
    let uri = project.uri_for("src/conf.tua");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let source = r#"function love.conf(t)
  local bad: number = "oops"
  local title = t.window.title
  local identity = t.identity -- Window itself can now be nil.
  t.modules.font
end
"#;
    project.write("src/conf.tua", source);
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
        hover_request(2, &uri, source, "bad: number"),
        completion_request(3, &uri, source, "t.modules.font"),
        inlay_hint_request(4, &uri, 0, 0, 6, 0),
    ]);
    let diagnostics = last_published_diagnostics(&output, &uri);
    let hints = response_with_id(&output, 4)["result"]
        .as_array()
        .expect("inlay hints should be an array");

    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic["code"] == "TL1100"),
        "{diagnostics:?}"
    );
    assert_hover_contains(&output, 2, "bad: number");
    assert_eq!(completion_with_label(&output, 3, "font")["label"], "font");
    for binding in ["local title", "local identity"] {
        let position = lsp_position_after(source, binding);
        assert!(
            hints.iter().any(|hint| {
                hint["position"] == position
                    && matches!(
                        hint["label"].as_str(),
                        Some(": string?" | ": string | nil" | ": nil | string")
                    )
            }),
            "{binding}: {hints:?}",
        );
    }
}
#[test]
fn semantic_features_use_current_types_during_unrecoverable_edits() {
    let uri = "file:///tmp/current-recovered-semantics.luau";
    let valid = r#"type Player = {
  hp: number,
}

local player: Player = { hp = 100 }
local health = player.hp
"#;
    let changed = valid
        .replace("hp: number", "hp: string")
        .replace("hp = 100", "hp = 'ready'");
    let invalid = format!("{changed}local unfinished = (\nlocal nextPlayer: Pl\n");
    let mut server = TestServer::new();

    server.send(did_open(uri, valid));
    server.send(did_change(uri, &invalid, 2));
    server.send(hover_request(3, uri, &invalid, "health ="));
    server.send(completion_request(4, uri, &invalid, "nextPlayer: Pl"));
    server.send(inlay_hint_request(5, uri, 0, 0, 8, 0));

    assert_hover_contains(server.output(), 3, "health: string");
    assert_eq!(
        completion_with_label(server.output(), 4, "Player")["detail"],
        "Player"
    );

    let hints = response_with_id(server.output(), 5)["result"]
        .as_array()
        .expect("inlay hints should be an array");

    let labels = inlay_hint_labels(hints);
    assert!(labels.contains(&": string"));
    assert!(!labels.contains(&": number"));
}

#[test]
fn incomplete_record_member_keeps_hover_and_completion_available() {
    let project = TempProject::new("incomplete-record-member");
    let uri = &project.uri_for("main.luau");
    let prefix = r#"local label = "ready"
local function draw(value: Display): string
  return value:render()
end
export type Display = {
  render: (self: Display) -> string,
"#;

    for partial_member in [
        "r",
        "resize:",
        "resize: (",
        "resize: (value",
        "resize: (value:",
        "resize: (value: {",
        "resize: (value: { text",
        "resize: (value: { text: string",
        "resize: (value: number) ->",
    ] {
        let source = format!("{prefix}  {partial_member}\n");
        let mut server = TestServer::new();
        server.send(initialize_with_root(1, project.uri()));
        server.send(did_open(uri, &source));
        server.send(completion_request(2, uri, &source, "return value:"));
        server.send(hover_request(3, uri, &source, "label ="));
        let output = server.output();
        let diagnostics = last_published_diagnostics(output, uri);

        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic["code"] == "TL0001"),
            "the original syntax error should remain visible while editor queries recover for `{partial_member}`: {diagnostics:#?}"
        );
        assert_eq!(
            completion_with_label(output, 2, "render")["detail"],
            "(Display) -> string",
            "{partial_member}",
        );
        assert_hover_contains(output, 3, "label: string");
    }
}

#[test]
fn missing_record_closer_keeps_following_alias_and_checked_members() {
    let project = TempProject::new("missing-record-closer-before-next-declaration");
    let uri = &project.uri_for("main.luau");
    let prefix = "export type Updatable = {\n  update: (self: Updatable, dt: number) -> (),\n";
    let suffix = r#"type Drawable = {
  draw: (self: Drawable) -> (),
}
local function render(value: Drawable)
  value:draw()
end
"#;
    for partial_member in ["", "  r\n", "  resize:\n"] {
        for export in ["", "export "] {
            let source = format!("{prefix}{partial_member}{export}{suffix}");
            let mut server = TestServer::new();
            server.send(initialize_with_root(1, project.uri()));
            server.send(did_open(uri, &source));
            server.send(completion_request(2, uri, &source, "  value:"));
            let output = server.output();
            let diagnostics = last_published_diagnostics(output, uri);

            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic["code"] == "TL0001"),
                "the incomplete first declaration must remain diagnosed: {diagnostics:#?}"
            );
            assert!(
                diagnostics.iter().all(|diagnostic| {
                    !diagnostic["message"]
                        .as_str()
                        .unwrap()
                        .contains("Unknown type 'Drawable'")
                }),
                "the following declaration must bind its checked type: {diagnostics:#?}"
            );
            assert_eq!(
                completion_with_label(output, 2, "draw")["detail"],
                "(Drawable) -> ()",
                "{source}"
            );
        }
    }
}
