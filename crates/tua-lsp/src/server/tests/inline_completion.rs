use super::*;

fn local_inline_request(id: u64, uri: &str, source: &str, needle: &str, version: i64) -> Value {
    let offset = source
        .rfind(needle)
        .map(|offset| offset + needle.len())
        .expect("needle should exist");
    let line_start = source[..offset].rfind('\n').map_or(0, |index| index + 1);
    let position = json!({
        "line": source[..offset].bytes().filter(|byte| *byte == b'\n').count(),
        "character": source[line_start..offset].encode_utf16().count()
    });
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tua/localInlineCompletion",
        "params": {
            "textDocument": {"uri": uri},
            "position": position,
            "documentVersion": version
        }
    })
}

fn standard_inline_request(id: u64, uri: &str, source: &str, needle: &str) -> Value {
    let mut request = local_inline_request(id, uri, source, needle, 0);
    request["method"] = json!("textDocument/inlineCompletion");
    request["params"]
        .as_object_mut()
        .expect("inline completion params should be an object")
        .remove("documentVersion");
    request["params"]["context"] = json!({"triggerKind": 1});
    request
}

fn enable_local_inline_completion(server: &mut TestServer) {
    server.send(did_change_configuration(json!({
        "completion": {
            "inline": {"enabled": true}
        }
    })));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn local_inline_completion_returns_current_file_recall() {
    let project = TempProject::new("local-inline");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "draw(player, score)\ndraw(player, ";
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, source));
    enable_local_inline_completion(&mut server);
    server.send(local_inline_request(1, uri, source, "draw(player, ", 1));

    let result = &response_with_id(server.output(), 1)["result"];
    assert_eq!(result["documentVersion"], 1);
    assert_eq!(result["items"][0]["insertText"], "score");
    assert_eq!(result["items"][0]["source"], "currentFile");
    assert_eq!(result["items"][0]["isSnippet"], false);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn standalone_inline_completion_reuses_current_buffer_without_project_patterns() {
    let temp = TempProject::new("standalone-local-inline");
    let uri = &temp.uri_for("main.luau");
    let source = "draw(player, score)\ndraw(player, ";
    temp.write("adjacent.luau", "draw(player, unrelated)\n");
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    enable_local_inline_completion(&mut server);
    server.send(local_inline_request(1, uri, source, "draw(player, ", 1));
    server.send(standard_inline_request(2, uri, source, "draw(player, "));

    let local = &response_with_id(server.output(), 1)["result"];
    assert_eq!(local["documentVersion"], 1);
    assert_eq!(local["items"][0]["insertText"], "score");
    assert_eq!(local["items"][0]["source"], "currentFile");
    let standard = &response_with_id(server.output(), 2)["result"];
    assert_eq!(standard[0]["insertText"], "score");

    let edited = source.replace("score", "lives");
    server.send(did_change(uri, &edited, 2));
    server.send(local_inline_request(3, uri, &edited, "draw(player, ", 1));
    server.send(standard_inline_request(4, uri, &edited, "draw(player, "));
    assert_eq!(
        response_with_id(server.output(), 3)["result"]["items"],
        json!([])
    );
    assert_eq!(
        response_with_id(server.output(), 4)["result"][0]["insertText"],
        "lives"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn standard_inline_completion_reuses_the_production_query() {
    let project = TempProject::new("standard-inline-luau");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "draw(player, score)\ndraw(player, ";
    let mut server = TestServer::new();
    server.send(initialize_with_root(2, project.uri()));
    assert_eq!(
        response_with_id(server.output(), 2)["result"]["capabilities"]["inlineCompletionProvider"],
        true
    );
    server.send(did_open(uri, source));
    enable_local_inline_completion(&mut server);
    server.send(standard_inline_request(1, uri, source, "draw(player, "));

    let result = &response_with_id(server.output(), 1)["result"];
    assert_eq!(result[0]["insertText"], "score");
    assert!(result[0].get("source").is_none());
    assert!(result[0].get("score").is_none());
    assert!(result[0].get("patternId").is_none());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn standard_inline_completion_is_empty_when_disabled() {
    let project = TempProject::new("standard-inline-disabled");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "draw(player, score)\ndraw(player, ";
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, source));
    server.send(standard_inline_request(1, uri, source, "draw(player, "));

    assert_eq!(response_with_id(server.output(), 1)["result"], json!([]));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn standard_inline_completion_encodes_snippet_insert_text() {
    let project = TempProject::new("standard-inline-snippet");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "whi";
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, source));
    enable_local_inline_completion(&mut server);
    server.send(standard_inline_request(1, uri, source, source));

    let insert_text = &response_with_id(server.output(), 1)["result"][0]["insertText"];
    assert_eq!(insert_text["kind"], "snippet");
    assert_eq!(insert_text["value"], "le ${1:condition} do\n  ${0}\nend");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn standard_inline_completion_honors_selected_completion_info() {
    let project = TempProject::new("standard-inline-selected");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "print(player.name)\nprint(player.name)\nprint(pla";
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, source));
    enable_local_inline_completion(&mut server);
    let mut request = standard_inline_request(1, uri, source, "print(pla");
    request["params"]["context"]["selectedCompletionInfo"] = json!({
        "text": "player",
        "range": {
            "start": {"line": 2, "character": 6},
            "end": {"line": 2, "character": 9}
        }
    });
    server.send(request);

    let item = &response_with_id(server.output(), 1)["result"][0];
    assert_eq!(item["insertText"], "player.name)");
    assert_eq!(item["range"]["start"], json!({"line": 2, "character": 6}));
    assert_eq!(item["range"]["end"], json!({"line": 2, "character": 9}));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn local_inline_completion_reads_only_the_adopted_project_corpus() {
    let temp = TempProject::new("inline-project-corpus");
    let source = "local Pattern = require('one.pattern')\ndraw(player,";
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/game/main.tua", source);
    temp.write(
        "src/game/sibling.tua",
        "draw(player, wrong)\ndraw(player, wrong)\n",
    );
    temp.write(
        "src/one/pattern.tua",
        "draw(player,score)\ndraw(player,score)\n",
    );
    temp.write("src/two/pattern.tua", "draw(player,score)\n");
    let uri = temp.uri_for("src/game/main.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_root(1, temp.uri()));
    server.handle_message(did_open(&uri, source));
    server.handle_message(did_change_configuration(json!({
        "completion": {
            "inline": {
                "enabled": true,
                "sources": {
                    "semantic": false,
                    "currentFile": false,
                    "project": true
                }
            }
        }
    })));
    server.drain_all_pending_slow_diagnostics();
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let due = server
        .next_pattern_corpus_due()
        .expect("pending corpus build");
    assert!(scheduler.dispatch_due_pattern_corpus(&mut server, due));
    let ServerEvent::RequestFinished(corpus) = event_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the corpus worker should finish")
    else {
        panic!("expected a completed corpus build");
    };
    scheduler.finish(&mut server, *corpus);
    assert_eq!(server.analysis.project_pattern_corpus_stats().files, 4);

    let inline = local_inline_request(2, &uri, source, source, 1);
    let mut output = scheduler.dispatch(&mut server, inline, Some(1));
    assert!(matches!(
        event_rx.recv_timeout(Duration::from_secs(10)),
        Ok(ServerEvent::SpeculativeReady)
    ));
    for result in scheduler.take_speculative_results() {
        output.extend(scheduler.finish(&mut server, result));
    }
    let result = &response_with_id(&output, 2)["result"];

    assert_eq!(result["items"][0]["insertText"], "score)");
    assert_eq!(result["items"][0]["source"], "project");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn statistical_completion_uses_normal_warm_adoption_and_refreshes_after_edits() {
    let temp = TempProject::new("inline-statistical-warm");
    let initial = "local point = 0\npoint =1";
    let shifted = "-- café\nlocal target = 0\ntarget =1";
    let incomplete = "-- café\nlocal target = 0\ntarget =";
    let training = |name: &str| format!("local {name} = 0\n{}", format!("{name} = 1\n").repeat(40));
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", initial);
    temp.write("src/train-a.tua", &training("position"));
    temp.write("src/train-b.tua", &training("velocity"));
    let uri = temp.uri_for("src/main.tua");
    let output = run_chunked_messages(vec![
        (
            Duration::ZERO,
            vec![
                initialize_with_root(1, temp.uri()),
                did_open(&uri, initial),
                did_change_configuration(json!({
                    "completion": {
                        "inline": {
                            "enabled": true,
                            "sources": {
                                "semantic": false,
                                "currentFile": false,
                                "project": false,
                                "statistical": true
                            }
                        }
                    }
                })),
            ],
        ),
        (
            Duration::from_millis(750),
            vec![did_change(&uri, shifted, 2)],
        ),
        (
            Duration::from_millis(1500),
            vec![did_change(&uri, incomplete, 3)],
        ),
        (
            Duration::from_millis(2250),
            vec![local_inline_request(2, &uri, incomplete, incomplete, 3)],
        ),
    ]);
    let result = &response_with_id(&output, 2)["result"];

    assert_eq!(result["items"][0]["insertText"], " 1");
    assert_eq!(result["items"][0]["source"], "projectStatistical");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn local_inline_completion_is_empty_when_disabled_or_stale() {
    let project = TempProject::new("local-inline-stale");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "draw(player, score)\ndraw(player, ";
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, source));
    server.send(local_inline_request(1, uri, source, "draw(player, ", 1));
    assert_eq!(
        response_with_id(server.output(), 1)["result"]["items"],
        json!([])
    );

    enable_local_inline_completion(&mut server);
    server.send(local_inline_request(2, uri, source, "draw(player, ", 0));
    assert_eq!(
        response_with_id(server.output(), 2)["result"]["items"],
        json!([])
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn selected_completion_uses_its_range_and_only_returns_an_extension() {
    let project = TempProject::new("local-inline-selected");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "print(player.name)\nprint(player.name)\nprint(pla";
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, source));
    enable_local_inline_completion(&mut server);
    let mut request = local_inline_request(1, uri, source, "print(pla", 1);
    request["params"]["selectedCompletion"] = json!({
        "text": "player",
        "range": {
            "start": {"line": 2, "character": 6},
            "end": {"line": 2, "character": 9}
        }
    });
    server.send(request);

    let item = &response_with_id(server.output(), 1)["result"]["items"][0];
    assert_eq!(item["insertText"], "player.name)");
    assert_eq!(item["range"]["start"], json!({"line": 2, "character": 6}));
    assert_eq!(item["range"]["end"], json!({"line": 2, "character": 9}));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn selected_completion_rejects_a_range_that_ends_after_the_cursor() {
    let project = TempProject::new("local-inline-selected-wide");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "print(player.name)\nprint(player.name)\nprint(pla)";
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, source));
    enable_local_inline_completion(&mut server);
    let mut request = local_inline_request(1, uri, source, "print(pla", 1);
    request["params"]["selectedCompletion"] = json!({
        "text": "player",
        "range": {
            "start": {"line": 2, "character": 6},
            "end": {"line": 2, "character": 10}
        }
    });
    server.send(request);

    assert_eq!(
        response_with_id(server.output(), 1)["result"]["items"],
        json!([])
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn selected_completion_uses_utf16_range_coordinates() {
    let project = TempProject::new("local-inline-selected-utf16");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let completed = "print(\"😀\", player.name)";
    let prefix = "print(\"😀\", ";
    let partial = format!("{prefix}pla");
    let source = format!("{completed}\n{completed}\n{partial}");
    let start_character = prefix.encode_utf16().count();
    let cursor_character = partial.encode_utf16().count();
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, &source));
    enable_local_inline_completion(&mut server);
    let mut request = local_inline_request(1, uri, &source, &partial, 1);
    request["params"]["selectedCompletion"] = json!({
        "text": "player",
        "range": {
            "start": {"line": 2, "character": start_character},
            "end": {"line": 2, "character": cursor_character}
        }
    });
    server.send(request);

    let item = &response_with_id(server.output(), 1)["result"]["items"][0];
    assert_eq!(item["insertText"], "player.name)");
    assert_eq!(
        item["range"],
        json!({
            "start": {"line": 2, "character": start_character},
            "end": {"line": 2, "character": cursor_character}
        })
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn local_inline_completion_preserves_utf16_cursor_ranges() {
    let project = TempProject::new("local-inline-utf16");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let prefix = "print(\"😀\", player, ";
    let source = format!("{prefix}score)\n{prefix}");
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, &source));
    enable_local_inline_completion(&mut server);
    server.send(local_inline_request(1, uri, &source, prefix, 1));

    let range = &response_with_id(server.output(), 1)["result"]["items"][0]["range"];
    assert_eq!(range["start"]["line"], 1);
    assert_eq!(range["start"]["character"], prefix.encode_utf16().count());
    assert_eq!(range["end"], range["start"]);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn cache_stats_and_health_report_inline_completion_work() {
    let project = TempProject::new("local-inline-observability");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = &project.uri_for("src/main.tua");
    let source = "print(player.name)\nprint(player.name)\nprint(pla";
    let mut server = TestServer::new();
    server.send(initialize_with_root(100, project.uri()));
    server.send(did_open(uri, source));
    enable_local_inline_completion(&mut server);
    server.send(local_inline_request(1, uri, source, "print(pla", 1));
    server.send(cache_stats_request(2));
    server.send(health_request(3));

    let stats = &response_with_id(server.output(), 2)["result"]["inlineCompletion"];
    assert_eq!(stats["requests"].as_u64(), Some(1));
    assert!(
        stats["cachePeek"]["hits"].as_u64().unwrap_or(0)
            + stats["cachePeek"]["misses"].as_u64().unwrap_or(0)
            >= 1
    );
    assert!(stats["candidateAttempts"].as_u64().unwrap_or(0) >= 1);
    assert!(stats["candidateParses"].as_u64().unwrap_or(0) >= 1);
    assert!(stats["candidateParseDistribution"]["one"].is_number());
    assert!(stats["candidateParseDistribution"]["two"].is_number());
    assert_eq!(stats["returnedParseDistribution"]["zero"].as_u64(), Some(0));
    assert_eq!(stats["returnedParseDistribution"]["one"].as_u64(), Some(1));
    assert_eq!(stats["returnedParseDistribution"]["two"].as_u64(), Some(0));
    assert!(stats["parsesPerRequest"].is_number());

    let health = &response_with_id(server.output(), 3)["result"];
    assert_eq!(health["inlineCompletion"]["requests"].as_u64(), Some(1));
    assert!(health["inlineCompletion"]["candidateParseDistribution"].is_object());
    assert!(health["inlineCompletion"]["returnedParseDistribution"].is_object());
    assert!(health["cache"]["inlineCurrentFile"]["hits"].is_number());
    assert!(health["cache"]["inlineCurrentFile"]["misses"].is_number());
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn adopted_luau_inline_completion_uses_standard_source_and_both_protocols() {
    let project = TempProject::new("adopted-inline");
    project.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    let source = "local score = (1 :: number)\nprint(score, 1)\nprint(score, ";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    enable_local_inline_completion(&mut server);
    server.send(local_inline_request(2, &uri, source, "print(score, ", 1));
    let output = response_with_id(server.output(), 2);
    assert_eq!(output["result"]["items"][0]["insertText"], "1", "{output}");
    server.send(standard_inline_request(3, &uri, source, "print(score, "));
    let output = response_with_id(server.output(), 3);
    assert_eq!(output["result"][0]["insertText"], "1", "{output}");
    server.send(local_inline_request(4, &uri, source, "print(score, ", 2));
    assert_eq!(
        response_with_id(server.output(), 4)["result"]["items"],
        json!([])
    );
}
