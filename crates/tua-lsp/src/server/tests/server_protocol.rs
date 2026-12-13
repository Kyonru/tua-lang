use super::*;

#[test]
fn exposes_server_name() {
    assert_eq!(server_name(), "tua-lsp");
}
#[test]
fn describes_tua_language_server() {
    assert!(server_description().contains("language server"));
}
#[test]
fn initialize_returns_server_capabilities() {
    let output = run_messages(vec![json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {}
    })]);

    assert_eq!(output.len(), 1);
    assert_eq!(output[0]["id"], 1);
    assert_eq!(output[0]["result"]["serverInfo"]["name"], "tua-lsp");
    assert_eq!(
        output[0]["result"]["capabilities"]["textDocumentSync"]["openClose"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["textDocumentSync"]["change"],
        2
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["textDocumentSync"]["save"]["includeText"],
        true
    );
    assert_eq!(output[0]["result"]["capabilities"]["hoverProvider"], true);
    assert_eq!(
        output[0]["result"]["capabilities"]["inlineCompletionProvider"],
        true
    );
    let completion_triggers = output[0]["result"]["capabilities"]["completionProvider"]
        ["triggerCharacters"]
        .as_array()
        .expect("completion trigger characters should be an array");
    for trigger in [":", ".", "\"", "'", "@", "-", "_", "a", "Z", "0"] {
        assert!(
            completion_triggers
                .iter()
                .any(|character| character == trigger),
            "completion trigger characters should include {trigger:?}"
        );
    }
    assert_eq!(
        output[0]["result"]["capabilities"]["completionProvider"]["resolveProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["completionProvider"]["completionItem"],
        Value::Null
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["signatureHelpProvider"]["triggerCharacters"],
        json!(["(", ","])
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["signatureHelpProvider"]["retriggerCharacters"],
        json!([")"])
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["definitionProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["typeDefinitionProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["implementationProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["callHierarchyProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["documentLinkProvider"]["resolveProvider"],
        false
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["linkedEditingRangeProvider"],
        Value::Null
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["documentHighlightProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["documentSymbolProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["selectionRangeProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["foldingRangeProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["codeActionProvider"]["codeActionKinds"],
        json!([
            "quickfix",
            "source.organizeImports",
            "source.sortImports",
            "source.removeUnusedImports",
            "source.tua.createMissingLoveCallbacks",
            "source.fixAll",
            "refactor.rewrite.dialogueText"
        ])
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["codeLensProvider"]["resolveProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["documentFormattingProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["documentRangeFormattingProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["documentOnTypeFormattingProvider"]
            ["firstTriggerCharacter"],
        "\n"
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["documentOnTypeFormattingProvider"]
            ["moreTriggerCharacter"],
        json!(["}", ")", "]", ",", "d"])
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["referencesProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["workspaceSymbolProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["renameProvider"]["prepareProvider"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["inlayHintProvider"]["resolveProvider"],
        false
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["semanticTokensProvider"]["legend"]["tokenTypes"],
        json!([
            "type",
            "function",
            "variable",
            "parameter",
            "property",
            "method",
            "class",
            "enum",
            "enumMember",
            "namespace",
            "event",
            "label",
            "decorator",
            "interface"
        ])
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["semanticTokensProvider"]["legend"]["tokenModifiers"],
        json!([
            "declaration",
            "readonly",
            "deprecated",
            "modification",
            "defaultLibrary",
            "propertyChain1",
            "propertyChain2",
            "propertyChain3",
            "propertyChain4"
        ])
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["semanticTokensProvider"]["full"]["delta"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["semanticTokensProvider"]["range"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["workspace"]["workspaceFolders"]["supported"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["workspace"]["workspaceFolders"]["changeNotifications"],
        true
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["workspace"]["fileOperations"]["willRename"]["filters"]
            [0]["pattern"]["glob"],
        "**/*"
    );
    assert_eq!(
        output[0]["result"]["capabilities"]["diagnosticProvider"],
        Value::Null
    );
}

#[test]
fn initialize_suppresses_standard_inline_provider_for_the_combined_extension_provider() {
    let output = run_messages(vec![json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "initializationOptions": {
                "combinedInlineCompletionProvider": true
            }
        }
    })]);

    assert_eq!(
        output[0]["result"]["capabilities"]["inlineCompletionProvider"],
        Value::Null
    );
}
#[test]
fn initialize_advertises_completion_label_details_when_supported() {
    let output = run_messages(vec![initialize_with_completion_label_details(1)]);

    assert_eq!(
        output[0]["result"]["capabilities"]["completionProvider"]["completionItem"]
            ["labelDetailsSupport"],
        true
    );
}
#[test]
fn initialize_advertises_pull_diagnostics_when_supported() {
    let temp = TempProject::new("pull-diagnostics-capability");
    temp.write("tua.toml", "source = \"src\"\n");
    let output = run_messages(vec![initialize_with_pull_diagnostics(1, temp.uri(), true)]);
    let provider = &output[0]["result"]["capabilities"]["diagnosticProvider"];

    assert_eq!(provider["interFileDependencies"], true);
    assert_eq!(provider["workspaceDiagnostics"], false);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn health_request_reports_server_revision_queues_cache_and_latency() {
    let project = TempProject::new("server-health-native");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "local player = { x = 1 }\nplayer.\n";
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(uri, source));
    server.send(trigger_character_completion_request(
        2, uri, source, "player.", ".",
    ));
    assert_completion_labels(server.output(), 2, ["x"]);
    server.send(health_request(3));

    let health = &response_with_id(server.output(), 3)["result"];

    assert!(health["revision"].is_number());
    assert_eq!(health["documents"]["open"].as_u64(), Some(1));
    assert!(health["workspaceWarm"]["coveragePercent"].is_number());
    assert!(health["workspaceWarm"]["queued"].is_number());
    assert!(health["queue"]["total"].is_number());
    assert!(health["cache"]["hits"].is_number());
    assert!(health["cache"]["misses"].is_number());
    assert!(health["cache"]["hitRate"].is_number());
    assert!(health["staleResults"]["total"].is_number());
    assert!(
        health["latency"]["recentCount"].as_u64().unwrap_or(0) >= 1,
        "health should include recently completed request timings"
    );
    assert!(health["latency"]["p95Ms"].is_number());
    assert!(
        health["latency"]["methods"]
            .as_array()
            .is_some_and(|methods| !methods.is_empty()),
        "health should include per-method latency buckets"
    );
}

#[test]
fn trace_initialization_options_emit_lsp_log_messages() {
    let mut server = TestServer::new();

    server.send(initialize_with_trace_options(
        1,
        json!({
            "trace": {
                "server": "messages"
            },
            "logVerbosity": "off"
        }),
    ));
    server.send(cache_stats_request(2));

    assert!(server.output().iter().any(|message| {
        message["method"] == "window/logMessage"
            && message["params"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("tua/cacheStats"))
    }));
}
#[test]
fn trace_notification_updates_logging_without_restart() {
    let mut server = TestServer::new();

    server.send(initialize_with_trace_options(
        1,
        json!({
            "trace": {
                "server": "off"
            },
            "logVerbosity": "off"
        }),
    ));
    server.send(cache_stats_request(2));

    assert!(!server.output().iter().any(|message| {
        message["method"] == "window/logMessage"
            && message["params"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("tua/cacheStats"))
    }));

    server.send(set_trace_notification(json!({
        "trace": {
            "server": "off"
        },
        "logVerbosity": "info"
    })));
    server.send(cache_stats_request(3));

    assert!(server.output().iter().any(|message| {
        message["method"] == "window/logMessage"
            && message["params"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("trace updated"))
    }));
    assert!(server.output().iter().any(|message| {
        message["method"] == "window/logMessage"
            && message["params"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("tua/cacheStats"))
    }));
}
#[test]
fn trace_summarizes_noisy_editor_background_requests() {
    let mut server = TestServer::new();
    let uri = "file:///tmp/trace-summary.tua";
    let source = "local value = 1\nprint(value)\n";

    server.send(initialize_with_trace_options(
        1,
        json!({
            "trace": {
                "server": "messages"
            },
            "logVerbosity": "debug"
        }),
    ));
    server.send(did_open(uri, source));
    server.send(text_document_diagnostic_request(2, uri));
    server.send(code_action_request(3, uri, 0, 0, 0, 16, Vec::new()));
    server.send(document_link_request(4, uri));
    server.send(inlay_hint_request(5, uri, 0, 0, 3, 0));
    server.send(folding_range_request(6, uri));
    server.send(document_symbol_request(7, uri));
    server.send(code_lens_request(8, uri));
    server.send(json!({
        "jsonrpc": "2.0",
        "method": "$/cancelRequest",
        "params": {
            "id": 8
        }
    }));
    server.send(hover_request(9, uri, source, "value"));

    let log_messages = server
        .output()
        .iter()
        .filter(|message| message["method"] == "window/logMessage")
        .filter_map(|message| message["params"]["message"].as_str())
        .collect::<Vec<_>>();
    let summaries = log_messages
        .iter()
        .filter(|message| message.contains("tua lsp trace summary"))
        .copied()
        .collect::<Vec<_>>();
    let combined = summaries.join("\n");

    assert_eq!(summaries.len(), 2, "{log_messages:#?}");
    assert!(summaries[0].contains("total=3"));
    assert!(summaries[1].contains("total=4"));
    assert!(combined.contains("textDocument/codeAction=1"));
    assert!(combined.contains("textDocument/codeLens=1"));
    assert!(combined.contains("$/cancelRequest=1"));
    assert!(
        log_messages
            .iter()
            .any(|message| message.contains("tua lsp request: textDocument/inlayHint")),
        "interactive inlay requests should remain visible in the trace: {log_messages:#?}"
    );
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn debug_trace_logs_typing_and_completion_state() {
    let project = TempProject::new("debug-trace-native");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let mut server = TestServer::new();
    let uri = &project.uri_for("src/main.tua");
    let source = "local outside_function = { x = 1 }\nprint(ou)\nprint(outside_function.x)\n";

    let mut initialize = initialize_with_trace_options(
        1,
        json!({
            "trace": {
                "server": "messages"
            },
            "logVerbosity": "debug"
        }),
    );
    initialize["params"]["rootUri"] = json!(project.uri());
    server.send(initialize);
    server.send(did_open(uri, source));
    server.send(did_change(uri, source, 2));
    server.send(invoked_completion_request(2, uri, source, "print(o"));
    assert_eq!(
        completion_with_label(server.output(), 2, "outside_function")["label"],
        "outside_function"
    );
    server.send(hover_request(4, uri, source, "outside_function"));
    server.send(definition_request(
        3,
        uri,
        source,
        "outside_function.x",
        "outside_function.".len(),
    ));

    let log_messages = server
        .output()
        .iter()
        .filter(|message| message["method"] == "window/logMessage")
        .filter_map(|message| message["params"]["message"].as_str())
        .collect::<Vec<_>>();

    assert!(
        log_messages.iter().all(|message| {
            message.starts_with("[lsp ")
                && message.get(28..31).is_some_and(|suffix| suffix == "Z] ")
        }),
        "LSP log messages should include UTC timestamps: {log_messages:#?}"
    );

    assert!(
        log_messages.iter().any(|message| {
            message.contains(&format!(
                "tua document opened: uri={uri} languageId=tua version=1"
            ))
        }),
        "debug trace should log document open state: {log_messages:#?}"
    );
    assert!(
        log_messages.iter().any(|message| message.contains(&format!(
            "tua document changed: uri={uri} version=2 changes=[range=full"
        ))),
        "debug trace should log document change state: {log_messages:#?}"
    );
    assert!(
        log_messages.iter().any(|message| {
            message.contains(&format!("tua completion response: id=2 uri={uri}"))
                && message.contains("docVersion=2")
                && message.contains("prefix=\"o\"")
                && message.contains("line=\"print(ou)\"")
                && message.contains("effectivePrefix=\"ou\"")
                && message.contains("items=")
                && message.contains("labels=")
                && message.contains("labelsMore=")
                && message.contains("elapsedMs=")
        }),
        "debug trace should log completion response state: {log_messages:#?}"
    );
    assert!(
        log_messages.iter().any(|message| {
            message.contains(&format!("tua definition response: id=3 uri={uri}"))
                && message.contains(&format!("result={uri}"))
                && message.contains("elapsedMs=")
        }),
        "debug trace should log definition response state: {log_messages:#?}"
    );
    assert!(
        log_messages.iter().any(|message| {
            message.contains(&format!("tua hover response: id=4 uri={uri}"))
                && message.contains("docVersion=2")
                && message.contains("result=hover")
                && message.contains("outside_function")
                && message.contains("elapsedMs=")
        }),
        "debug trace should log hover response state: {log_messages:#?}"
    );
}
