use super::*;

#[test]
fn inline_context_and_validation_are_versioned_and_stale_safe() {
    let temp = TempProject::new("standalone-model-validation");
    let uri = &temp.uri_for("main.luau");
    let source = "local value: number = ";
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    server.send(inline_context_request(
        1,
        uri,
        source,
        "local value: number = ",
        1,
    ));

    let context = response_with_id(server.output(), 1)["result"].clone();
    assert_eq!(context["documentVersion"], 1);
    assert_eq!(context["completionScope"], "local");
    assert_eq!(context["maxCompletionLines"], 8);
    assert_eq!(context["maxCompletionBytes"], 1024);
    assert!(context["analysisRevision"].as_u64().is_some());
    assert!(context["sourceFingerprint"].as_str().is_some());
    assert!(context["prompt"]
        .as_str()
        .is_some_and(|prompt| prompt.contains("Standard Luau syntax")));

    server.send(validate_request(2, uri, &context, "1", 1));
    let accepted = &response_with_id(server.output(), 2)["result"];
    assert_eq!(accepted["status"], "accepted");
    assert_eq!(accepted["insertText"], "1");

    server.send(validate_request(3, uri, &context, "\"wrong\"", 1));
    let wrong = &response_with_id(server.output(), 3)["result"];
    assert_eq!(wrong["status"], "rejected");
    assert_eq!(wrong["reason"], "new_error");

    server.send(validate_request(8, uri, &context, "{", 1));
    let unfinished = &response_with_id(server.output(), 8)["result"];
    assert_eq!(unfinished["status"], "rejected");
    assert_eq!(unfinished["reason"], "new_error");

    let config_uri = temp.uri_for(".luaurc");
    server.send(did_open(&config_uri, r#"{"languageMode":"strict"}"#));
    server.send(validate_request(4, uri, &context, "1", 1));
    let stale = &response_with_id(server.output(), 4)["result"];
    assert_eq!(stale["status"], "rejected");
    assert_eq!(stale["reason"], "stale");

    server.send(inline_context_request(5, uri, source, source, 1));
    let refreshed = response_with_id(server.output(), 5)["result"].clone();
    assert_ne!(refreshed["analysisRevision"], context["analysisRevision"]);
    server.send(validate_request(6, uri, &refreshed, "1", 1));
    assert_eq!(
        response_with_id(server.output(), 6)["result"]["status"],
        "accepted"
    );

    server.send(did_change(uri, "local value: number = 2", 2));
    server.send(validate_request(7, uri, &refreshed, "1", 1));
    assert_eq!(
        response_with_id(server.output(), 7)["result"]["reason"],
        "stale"
    );
}

#[test]
fn inline_context_skips_comments_and_converts_utf16_positions() {
    let temp = TempProject::new("standalone-model-utf16-comments");
    let uri = &temp.uri_for("main.luau");
    let prefix = "local icon = \"😀\"; local value = ";
    let source = format!("{prefix}\n-- no completion");
    let mut server = TestServer::new();
    server.send(did_open(uri, &source));

    server.send(json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tua/inlineCompletionContext",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": 0, "character": prefix.encode_utf16().count()},
            "documentVersion": 1,
            "contextBytes": 4096
        }
    }));
    let context = &response_with_id(server.output(), 1)["result"];
    assert!(context["prompt"]
        .as_str()
        .is_some_and(|prompt| prompt.ends_with(prefix)));
    assert_eq!(
        context["range"]["start"]["character"],
        prefix.encode_utf16().count()
    );

    server.send(json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tua/inlineCompletionContext",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": 1, "character": 8},
            "documentVersion": 1
        }
    }));
    assert!(response_with_id(server.output(), 2)["result"].is_null());
}

#[test]
fn inline_context_reports_complete_function_generation_scope() {
    let temp = TempProject::new("standalone-model-function-scope");
    let uri = &temp.uri_for("main.luau");
    let source = "function update(dt: number)\n  ";
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    server.send(inline_context_request(1, uri, source, source, 1));

    let context = response_with_id(server.output(), 1)["result"].clone();
    assert_eq!(context["completionScope"], "function");
    assert_eq!(context["maxCompletionLines"], 64);
    assert_eq!(context["maxCompletionBytes"], 8 * 1024);
    assert!(context["prompt"]
        .as_str()
        .is_some_and(|prompt| prompt.contains("Complete the remainder of the current function")));

    let statements = ["print(dt)"; 10].join("\n  ");
    let body = format!("{statements}\nend");
    server.send(validate_request(2, uri, &context, &body, 1));
    assert_eq!(
        response_with_id(server.output(), 2)["result"]["status"],
        "accepted"
    );
}

fn inline_context_request(id: u64, uri: &str, source: &str, needle: &str, version: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tua/inlineCompletionContext",
        "params": {
            "textDocument": {"uri": uri},
            "position": lsp_position_after(source, needle),
            "documentVersion": version,
            "contextBytes": 4096
        }
    })
}

fn validate_request(id: u64, uri: &str, context: &Value, candidate: &str, version: u64) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tua/validateInlineCompletion",
        "params": {
            "textDocument": {"uri": uri},
            "position": context["position"],
            "documentVersion": version,
            "contextId": context["contextId"],
            "analysisRevision": context["analysisRevision"],
            "contextBytes": context["contextBytes"],
            "sourceFingerprint": context["sourceFingerprint"],
            "candidate": candidate
        }
    })
}

#[test]
fn model_context_and_stale_rejection_round_trip_utf16_positions() {
    let temp = TempProject::new("standalone-model-utf16-version");
    let uri = &temp.uri_for("main.luau");
    let source = "local label = '😀'; local value: number = ";
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    server.send(inline_context_request(
        1,
        uri,
        source,
        "local value: number = ",
        1,
    ));
    let context = response_with_id(server.output(), 1)["result"].clone();
    let expected = lsp_position_after(source, "local value: number = ");
    assert_eq!(context["position"], expected);
    server.send(validate_request(2, uri, &context, "1", 1));
    assert_eq!(
        response_with_id(server.output(), 2)["result"]["status"],
        "accepted"
    );
    server.send(did_change(uri, source, 2));
    server.send(validate_request(3, uri, &context, "1", 1));
    let stale = &response_with_id(server.output(), 3)["result"];
    assert_eq!(stale["status"], "rejected");
    assert_eq!(stale["range"]["start"], expected);
}
