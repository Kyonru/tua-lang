use super::*;

#[test]
fn config_completion_suggests_root_keys_and_sections() {
    let uri = test_file_uri!("tua.toml");
    let source = "sou";
    let output = run_messages(vec![
        did_open(uri, source),
        completion_request(2, uri, source, "sou"),
    ]);
    let labels = completion_labels(&output, 2);

    assert!(labels.contains(&"source"));
    assert!(labels.contains(&"[diagnostics]"));
}

#[test]
fn config_completion_suggests_section_keys_and_enum_values() {
    let key_uri = test_file_uri!("keys/tua.toml");
    let value_uri = test_file_uri!("values/tua.toml");
    let section_source = "[diagnostics]\nmiss";
    let value_source = "[emit]\nannotation_mode = \"";

    let key_output = run_messages(vec![
        did_open(key_uri, section_source),
        completion_request(2, key_uri, section_source, "miss"),
    ]);
    let value_output = run_messages(vec![
        did_open(value_uri, value_source),
        completion_request(3, value_uri, value_source, "annotation_mode = \""),
    ]);
    let key_labels = completion_labels(&key_output, 2);
    let value_labels = completion_labels(&value_output, 3);

    assert!(key_labels.contains(&"missing_requires"));
    assert_eq!(value_labels, ["\"off\"", "\"luacats\""]);
}

#[test]
fn config_completion_understands_localization_catalog_array_sections() {
    let uri = test_file_uri!("localization-config/tua.toml");
    let source = "[i18n]\nenabled = true\n[[i18n.catalogs]]\nlo";
    let output = run_messages(vec![
        did_open(uri, source),
        completion_request(2, uri, source, "\nlo"),
    ]);
    let labels = completion_labels(&output, 2);
    assert!(labels.contains(&"locale"));
    assert!(labels.contains(&"path"));
}

#[test]
fn localization_config_suggests_existing_catalog_paths() {
    let project = TempProject::new("localization-config-path");
    project.write("src/locales/en.lua", "return { en = {} }");
    let source = "source = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = \"locales/e";
    project.write("tua.toml", source);
    let uri = project.uri_for("tua.toml");
    let output = run_messages(vec![
        did_open(&uri, source),
        completion_request(2, &uri, source, "path = \"locales/e"),
    ]);
    assert_completion_labels(&output, 2, ["locales/en.lua"]);
    let item = &response_with_id(&output, 2)["result"][0];
    assert_eq!(item["textEdit"]["newText"], "\"locales/en.lua\"");

    let with_comment = "source = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = \"locales/e\" # keep this note";
    let output = run_messages(vec![
        did_open(&uri, with_comment),
        completion_request(3, &uri, with_comment, "path = \"locales/e\""),
    ]);
    let item = &response_with_id(&output, 3)["result"][0];
    assert_eq!(item["textEdit"]["range"]["end"]["character"], 18);
}

#[test]
fn config_hover_documents_schema_settings() {
    let uri = test_file_uri!("tua.toml");
    let source = "[format]\nline_width = 100\n";
    let output = run_messages(vec![
        did_open(uri, source),
        hover_request(2, uri, source, "line_width"),
    ]);

    assert_hover_contains(&output, 2, "Preferred maximum formatted line width.");
    assert_hover_contains(&output, 2, "format.line_width = 100");
}

#[test]
fn config_code_action_fixes_unknown_key_suggestions() {
    let uri = test_file_uri!("tua.toml");
    let source = "[diagnostics]\nmissing_requirez = true\n";
    let diagnostic = Diagnostic::error(
        "tua.toml",
        2,
        1,
        "unknown diagnostics config key `missing_requirez`; did you mean `missing_requires`?",
    )
    .with_code(tua_core::DiagnosticCode::CONFIG_PARSE)
    .with_range(2, 1, 2, 17);
    let output = run_messages(vec![
        did_open(uri, source),
        code_action_request(
            2,
            uri,
            1,
            0,
            1,
            17,
            vec![protocol::lsp_diagnostic_from_core(diagnostic, "")],
        ),
    ]);
    let action = code_action_result(&output, 2, 0);

    assert_eq!(action["title"], "Rename config key to `missing_requires`");
    assert_eq!(action["kind"], "quickfix");
    assert_eq!(
        action["edit"]["changes"][uri][0]["newText"],
        "missing_requires"
    );
}

#[test]
fn adopted_project_configuration_reports_overlay_errors_and_offers_schema_edits() {
    let project = TempProject::new("adopted-configuration-diagnostics");
    let saved = "language = \"luau\"\n";
    let source =
        format!("{saved}diagnostics = {{ globals = [\"🕹️\"], missing_requirez = true }}\n");
    project.write("tua.toml", saved);
    let uri = project.uri_for("tua.toml");
    let pull = |id| {
        json!({"jsonrpc":"2.0","id":id,"method":"textDocument/diagnostic",
        "params":{"textDocument":{"uri":uri}}})
    };
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send(did_open(&uri, &source));
    server.send(pull(2));
    let diagnostic = response_with_id(server.output(), 2)["result"]["items"][0].clone();
    assert_eq!(diagnostic["code"], "TL3001");
    assert!(diagnostic["message"]
        .as_str()
        .unwrap()
        .contains("missing_requires"));
    let range = json!({
        "start": lsp_position_of(&source, "missing_requirez"),
        "end": lsp_position_after(&source, "missing_requirez"),
    });
    assert_eq!(diagnostic["range"], range);
    server.send(code_action_request_with_only(
        3,
        &uri,
        &["quickfix"],
        vec![diagnostic.clone()],
    ));
    let action = code_action_result(server.output(), 3, 0);
    let edit = &action["edit"]["changes"][&uri][0];
    assert_eq!(edit["range"], range);
    assert_eq!(edit["newText"], "missing_requires");
    server.send(code_action_request_with_only(
        4,
        &uri,
        &["source.fixAll"],
        vec![diagnostic],
    ));
    assert_eq!(response_with_id(server.output(), 4)["result"], json!([]));

    let corrected = source.replace("missing_requirez", "missing_requires");
    server.send(did_change(&uri, &corrected, 2));
    server.send(pull(5));
    assert_eq!(
        response_with_id(server.output(), 5)["result"]["items"],
        json!([])
    );
    assert_eq!(
        std::fs::read_to_string(project.path.join("tua.toml")).unwrap(),
        saved
    );
}

#[test]
fn dialogue_setup_proposes_config_and_generates_a_starter() {
    let source = "# Keep this comment\nsource = 'src'\n[dialogue]\npreview_view = 'read' # keep\n";
    let output = run_messages(vec![json!({
        "jsonrpc": "2.0",
        "id": 21,
        "method": "tua/dialogueSetup",
        "params": {"configText": source}
    })]);
    let inspected = &response_with_id(&output, 21)["result"];
    assert_eq!(
        inspected["explicitFields"],
        json!(["source", "dialogue.preview_view"])
    );
    let mut values = inspected["values"].clone();
    assert_eq!(values["dialogue"]["directory"], "dialogue");
    values["dialogue"]["preview_view"] = json!("flow");
    values["dialogue"]["characters"] = json!("cast");
    let output = run_messages(vec![json!({
        "jsonrpc": "2.0",
        "id": 22,
        "method": "tua/dialogueSetup",
        "params": {"configText": source, "values": values, "starterId": "harbor.welcome"}
    })]);
    let result = &response_with_id(&output, 22)["result"];
    let proposed = result["proposedText"].as_str().unwrap();
    assert!(proposed.contains("# Keep this comment"));
    assert!(proposed.contains("# keep"));
    assert_eq!(
        tua_core::config::parse_config(proposed)
            .unwrap()
            .dialogue
            .preview_view,
        "flow"
    );
    assert!(result["starterSource"]
        .as_str()
        .unwrap()
        .contains("@characters Cast \"cast\""));
    values["dialogue"]["directory"] = json!("../escape");
    let output = run_messages(vec![json!({
        "jsonrpc": "2.0",
        "id": 23,
        "method": "tua/dialogueSetup",
        "params": {"configText": source, "values": values}
    })]);
    assert_eq!(response_with_id(&output, 23)["error"]["code"], -32602);
}
