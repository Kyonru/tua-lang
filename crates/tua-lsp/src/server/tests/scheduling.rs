use super::*;

#[test]
fn large_file_fast_diagnostics_publish_only_for_the_latest_document() {
    let uri = "file:///tmp/large-fast-diagnostics.tua";
    let filler = "-- representative source line\n".repeat(3_000);
    let bad = format!("{filler}local value: number = \"bad\"\n");
    let good = format!("{filler}local value: number = 1\n");
    assert!(bad.len() >= ASYNC_FAST_DIAGNOSTICS_SOURCE_BYTES);
    let mut server = LspServer::default();

    assert!(server.handle_message(did_open(uri, &bad)).is_none());
    let (pending_uri, old) = server
        .take_next_due_fast_diagnostic(Instant::now())
        .expect("large document should queue fast diagnostics");
    assert_eq!(pending_uri, uri);
    let old_diagnostics = server.fast_diagnostics_for(uri);
    assert!(old_diagnostics.iter().any(|item| item["code"] == "TL1003"));

    assert!(server.handle_message(did_change(uri, &good, 2)).is_none());
    assert!(server
        .finish_fast_diagnostics(uri, old, old_diagnostics)
        .is_none());
    let (_, current) = server
        .take_next_due_fast_diagnostic(Instant::now())
        .expect("latest edit should queue a replacement pass");
    let current_diagnostics = server.fast_diagnostics_for(uri);
    assert!(current_diagnostics
        .iter()
        .all(|item| item["code"] != "TL1003"));
    let publication = server
        .finish_fast_diagnostics(uri, current, current_diagnostics)
        .expect("latest diagnostics should publish");
    assert_eq!(publication["method"], "textDocument/publishDiagnostics");
    assert!(publication["params"]["diagnostics"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn large_project_fast_diagnostics_do_not_block_the_coordinator() {
    let temp = TempProject::new("large-project-fast-diagnostics");

    temp.write("tua.toml", "source = \"src\"\n");
    for index in 0..ASYNC_FAST_DIAGNOSTICS_PROJECT_FILES {
        temp.write(
            &format!("src/module_{index:03}.tua"),
            &format!("return {{ value = {index} }}\n"),
        );
    }
    let uri = temp.uri_for("src/main.tua");
    temp.write("src/main.tua", "local value: number = 1\n");
    let mut server = LspServer::default();

    server.handle_message(initialize_with_root(1, temp.uri()));
    assert!(server
        .handle_message(did_open(&uri, "local value: number = 1\n"))
        .is_none());
    let (pending_uri, _) = server
        .take_next_due_fast_diagnostic(Instant::now())
        .expect("large projects should queue fast diagnostics off the coordinator");

    assert_eq!(pending_uri, uri);
}

#[test]
fn large_file_fast_diagnostics_worker_publishes_without_coordinator_checking() {
    let uri = "file:///tmp/large-fast-worker.tua";
    let source = format!(
        "{}local value: number = \"bad\"\n",
        "-- representative source line\n".repeat(3_000)
    );
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let mut server = LspServer::default();

    assert!(server.handle_message(did_open(uri, &source)).is_none());
    assert!(scheduler.dispatch_due_fast_diagnostic(&mut server, Instant::now()));
    let ServerEvent::RequestFinished(result) = event_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("fast diagnostic worker should finish")
    else {
        panic!("expected a completed fast diagnostic job");
    };
    let publications = scheduler.finish(&mut server, *result);
    assert!(publications.iter().any(|message| {
        message["method"] == "textDocument/publishDiagnostics"
            && message["params"]["diagnostics"]
                .as_array()
                .is_some_and(|items| items.iter().any(|item| item["code"] == "TL1003"))
    }));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn large_inlay_batch_does_not_queue_interactive_completion_behind_hints() {
    let project = TempProject::new("inlay-interactive-completion");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    let inlay_uri = &project.uri_for("src/large.luau");
    let completion_uri = &project.uri_for("src/main.tua");
    let large = (0..3_000)
        .map(|index| format!("local value_{index:04} = {index}\n"))
        .collect::<String>();
    let small = "local player = { hp = 1 }\nplayer.\n";
    let mut messages = vec![
        initialize_with_root(1, project.uri()),
        did_open(inlay_uri, &large),
        did_open(completion_uri, small),
    ];
    for index in 0..2 {
        messages.push(inlay_hint_request(
            10 + index,
            inlay_uri,
            index as usize,
            0,
            3_000,
            0,
        ));
    }
    messages.push(invoked_completion_request(
        30,
        completion_uri,
        small,
        "player.",
    ));
    let output = run_messages(messages);
    let completion_index = response_index_with_id(&output, 30);
    assert!(
        completion_index < response_index_with_id(&output, 10),
        "completion should not wait behind a queued large-file inlay batch"
    );
    let completions = response_with_id(&output, 30)["result"]["items"]
        .as_array()
        .expect("completion should return items");
    assert!(completions.iter().any(|item| item["label"] == "hp"));
}

fn enable_scheduled_local_inline_completion(server: &mut LspServer) {
    let _ = server.handle_message(did_change_configuration(json!({
        "completion": {"inline": {"enabled": true}}
    })));
}

#[cfg(feature = "luau-migration-spike")]
fn adopted_inline_test_document(name: &str) -> (TempProject, LspServer, String) {
    let project = TempProject::new(name);
    let source = "local value = 1\n";
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = LspServer::default();
    let _ = server.handle_message(initialize_with_root(1, project.uri()));
    let _ = server.handle_message(did_open(&uri, source));
    enable_scheduled_local_inline_completion(&mut server);
    (project, server, uri)
}

fn enable_project_pattern_corpus(server: &mut LspServer) {
    let _ = server.handle_message(did_change_configuration(json!({
        "completion": {
            "inline": {
                "enabled": true,
                "sources": {"project": true}
            }
        }
    })));
}

fn finish_pattern_work(server: &mut LspServer, work: PatternCorpusWork) {
    let started = Instant::now();
    let PatternCorpusWork {
        generation,
        paths,
        operation,
    } = work;
    let PatternCorpusOperation::Files {
        inputs,
        project_model,
        retrieval_limits,
    } = operation
    else {
        panic!("test helper expected file build work");
    };
    let entries = inputs
        .into_iter()
        .map(|input| {
            tua_core::PatternCorpusBatchEntry::File(input.build(&project_model, retrieval_limits))
        })
        .collect();
    server.finish_pattern_corpus(scheduler::PatternCorpusWorkerResult {
        generation,
        paths,
        entries,
        remerge: None,
        unfinished_paths: Vec::new(),
        cancelled: false,
        elapsed_ms: started.elapsed().as_millis() as u64,
        disposed: false,
    });
}

fn finish_remerge_work(server: &mut LspServer, work: PatternCorpusWork) {
    let PatternCorpusWork {
        generation,
        paths,
        operation,
    } = work;
    let PatternCorpusOperation::Remerge(prepared) = operation else {
        panic!("test helper expected remerge work");
    };
    server.finish_pattern_corpus(scheduler::PatternCorpusWorkerResult {
        generation,
        paths,
        entries: Vec::new(),
        remerge: Some(prepared.build()),
        unfinished_paths: Vec::new(),
        cancelled: false,
        elapsed_ms: 0,
        disposed: false,
    });
}

fn wait_for_speculative_results(
    scheduler: &RequestScheduler,
    expected: usize,
) -> Vec<scheduler::WorkerResult> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut results = Vec::new();
    loop {
        results.extend(scheduler.take_speculative_results());
        if results.len() >= expected {
            return results;
        }
        assert!(
            Instant::now() < deadline,
            "speculative worker should return before the test deadline"
        );
        std::thread::yield_now();
    }
}

#[test]
fn scheduler_bounds_total_requests_including_deferred_work() {
    let mut server = LspServer::default();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    for id in 0..scheduler::MAX_PENDING_REQUESTS {
        let output = scheduler.dispatch(
            &mut server,
            document_symbol_request(id as u64, &format!("file:///tmp/burst-{id}.tua")),
            None,
        );
        assert!(output.is_empty(), "{output:?}");
        assert!(scheduler.in_flight_count() <= scheduler::MAX_IN_FLIGHT_JOBS);
    }
    let rejected = scheduler::MAX_PENDING_REQUESTS as u64;
    let output = scheduler.dispatch(
        &mut server,
        document_symbol_request(rejected, "file:///tmp/overflow.tua"),
        None,
    );
    assert_eq!(response_with_id(&output, rejected)["error"]["code"], -32000);
    // IDs remain reserved while deferred, and cancelling frees their capacity.
    let output = scheduler.dispatch(
        &mut server,
        document_symbol_request(100, "file:///tmp/duplicate.tua"),
        None,
    );
    assert_eq!(response_with_id(&output, 100)["error"]["code"], -32600);
    assert_eq!(scheduler.cancel(&json!(100))[0]["error"]["code"], -32800);
    assert!(scheduler
        .dispatch(
            &mut server,
            document_symbol_request(rejected, "file:///tmp/overflow.tua"),
            None
        )
        .is_empty());
}

#[test]
fn scheduler_drains_editor_bursts_and_cancels_stale_deferred_requests() {
    let mut server = LspServer::default();
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let changed_uri = "file:///tmp/burst-40.tua";
    let _ = server.handle_message(did_open(changed_uri, "local before = 1\n"));
    for id in 0..60 {
        assert!(scheduler
            .dispatch(
                &mut server,
                document_symbol_request(id, &format!("file:///tmp/burst-{id}.tua")),
                Some(1)
            )
            .is_empty());
    }
    let mut output = scheduler.cancel(&json!(30));
    assert_eq!(output[0]["error"]["code"], -32800);
    let _ = server.handle_message(did_change(changed_uri, "local after = 2\n", 2));
    output.extend(scheduler.cancel_stale_document_requests(
        changed_uri,
        server.document_generations.get(changed_uri).copied(),
        Some(2),
    ));
    assert_eq!(response_with_id(&output, 40)["error"]["code"], -32801);
    while scheduler.has_in_flight() {
        while let Some(messages) = scheduler.dispatch_deferred(&mut server) {
            output.extend(messages);
        }
        if !scheduler.has_in_flight() {
            break;
        }
        if let ServerEvent::RequestFinished(result) = event_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("queued editor requests should complete")
        {
            output.extend(scheduler.finish(&mut server, *result));
        }
        assert!(scheduler.in_flight_count() <= scheduler::MAX_IN_FLIGHT_JOBS);
    }
    for id in 0..60 {
        assert_eq!(
            output.iter().filter(|message| message["id"] == id).count(),
            1
        );
        if id != 30 && id != 40 {
            assert!(response_with_id(&output, id).get("error").is_none());
        }
    }
}

#[test]
fn finishing_a_worker_leaves_room_for_new_input_before_draining_backlog() {
    let mut server = LspServer::default();
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    for id in 0..40 {
        assert!(scheduler
            .dispatch(
                &mut server,
                document_symbol_request(id, &format!("file:///tmp/latency-{id}.tua")),
                None
            )
            .is_empty());
    }
    let before = scheduler.in_flight_count();
    let result = loop {
        if let ServerEvent::RequestFinished(result) = event_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("worker should finish")
        {
            break result;
        }
    };
    scheduler.finish(&mut server, *result);
    assert_eq!(
        scheduler.in_flight_count(),
        before - 1,
        "finishing must not refill the queue before the coordinator checks input"
    );
    assert!(scheduler.dispatch_deferred(&mut server).is_some());
    assert_eq!(
        scheduler.in_flight_count(),
        before,
        "only one deferred job is dispatched per coordinator input check"
    );
}

#[test]
fn slow_diagnostics_reserve_capacity_for_client_requests() {
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let mut server = LspServer::default();

    for index in 0..=crate::server::scheduler::MAX_IN_FLIGHT_JOBS {
        let uri = format!("file:///tmp/diagnostic-capacity-{index}.tua");
        let _ = server.handle_message(did_open(&uri, "local value = 1\n"));
    }
    let due = server
        .next_slow_diagnostics_due()
        .expect("slow diagnostics should be queued")
        + Duration::from_secs(1);

    for _ in 0..(crate::server::scheduler::MAX_IN_FLIGHT_JOBS / 2) {
        assert!(scheduler.dispatch_due_slow_diagnostic(&mut server, due));
    }
    assert!(!scheduler.dispatch_due_slow_diagnostic(&mut server, due));

    let output = scheduler.dispatch(
        &mut server,
        document_link_request(1, "file:///tmp/diagnostic-capacity-0.tua"),
        None,
    );
    assert!(output.iter().all(|message| message.get("error").is_none()));
}

#[test]
fn slow_diagnostics_do_not_consume_the_last_client_request_slot() {
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let mut server = LspServer::default();
    let uri = "file:///tmp/diagnostic-follow-up-capacity.tua";
    let _ = server.handle_message(did_open(uri, "local value = 1\n"));
    let due = server
        .next_slow_diagnostics_due()
        .expect("slow diagnostics should be queued")
        + Duration::from_secs(1);

    for id in 0..(crate::server::scheduler::MAX_IN_FLIGHT_JOBS - 1) {
        let output = scheduler.dispatch(
            &mut server,
            json!({"jsonrpc":"2.0", "id":id, "method":"tua/unknown", "params":{}}),
            None,
        );
        assert!(output.iter().all(|message| message.get("error").is_none()));
    }

    assert!(
        !scheduler.dispatch_due_slow_diagnostic(&mut server, due),
        "internal diagnostics must leave capacity for a follow-up editor request"
    );
    let output = scheduler.dispatch(
        &mut server,
        json!({
            "jsonrpc":"2.0",
            "id":crate::server::scheduler::MAX_IN_FLIGHT_JOBS,
            "method":"tua/unknown",
            "params":{}
        }),
        None,
    );
    assert!(output.iter().all(|message| message.get("error").is_none()));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn non_interactive_bursts_reserve_capacity_for_interactive_requests() {
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let mut server = LspServer::default();
    let source = "local profile_primary = { label = \"ready\" }\nprofile_primary.la\n";
    let project = TempProject::new("background-capacity-completion");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    let uri = &project.uri_for("src/main.tua");
    let _ = server.handle_message(initialize_with_root(1, project.uri()));
    let _ = server.handle_message(did_open(uri, source));
    enable_scheduled_local_inline_completion(&mut server);

    for id in 0..(crate::server::scheduler::MAX_IN_FLIGHT_JOBS * 3 / 4) {
        let output = scheduler.dispatch(
            &mut server,
            inlay_hint_request(id as u64, uri, id, 0, id + 1, 0),
            None,
        );
        assert!(output.iter().all(|message| message.get("error").is_none()));
    }

    let rejected_id = crate::server::scheduler::MAX_IN_FLIGHT_JOBS as u64;
    let output = scheduler.dispatch(
        &mut server,
        inlay_hint_request(rejected_id, uri, rejected_id as usize, 0, 100, 0),
        None,
    );
    assert!(
        output.is_empty(),
        "background request should wait for a worker"
    );

    let output = scheduler.dispatch(
        &mut server,
        json!({
            "jsonrpc": "2.0",
            "id": rejected_id + 1,
            "method": "tua/localInlineCompletion",
            "params": {
                "textDocument": {"uri": uri},
                "position": {"line": 1, "character": 18},
                "documentVersion": 1
            }
        }),
        Some(1),
    );
    assert!(
        output.iter().all(|message| message.get("error").is_none()),
        "background requests must not consume the dedicated inline lane"
    );

    let output = scheduler.dispatch(
        &mut server,
        invoked_completion_request(rejected_id + 2, uri, source, "profile_primary.la"),
        None,
    );
    assert!(output.iter().all(|message| message.get("error").is_none()));
}

#[test]
fn newer_local_inline_request_cancels_the_older_request_for_the_same_document() {
    let uri = "file:///tmp/newest-inline.tua";
    let mut server = LspServer::default();
    let _ = server.handle_message(did_open(uri, "local value = 1\n"));
    enable_scheduled_local_inline_completion(&mut server);
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let request = |id, delay_ms| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tua/localInlineCompletion",
            "params": {
                "textDocument": {"uri": uri},
                "position": {"line": 0, "character": 15},
                "documentVersion": 1,
                "testDelayMs": delay_ms
            }
        })
    };

    assert!(scheduler
        .dispatch(&mut server, request(1, 100), Some(1))
        .iter()
        .all(|message| message.get("error").is_none()));
    let deadline = Instant::now() + Duration::from_millis(100);
    while scheduler.speculative_pending_count() != 0 {
        assert!(Instant::now() < deadline, "the first request should start");
        std::thread::yield_now();
    }
    let output = scheduler.dispatch(&mut server, request(2, 0), Some(1));

    assert_eq!(response_with_id(&output, 1)["error"]["code"], -32800);
    assert_eq!(scheduler.in_flight_count(), 1);

    let mut results = wait_for_speculative_results(&scheduler, 2).into_iter();
    let old = results.next().expect("superseded physical result");
    assert!(
        scheduler.finish(&mut server, old).is_empty(),
        "the superseded worker result must stay suppressed"
    );
    let latest = results.next().expect("latest physical result");
    let output = scheduler.finish(&mut server, latest);
    assert!(response_with_id(&output, 2).get("error").is_none());
    assert_eq!(scheduler.in_flight_count(), 0);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn standard_and_custom_inline_requests_share_newest_wins_cancellation() {
    let (_project, mut server, uri) = adopted_inline_test_document("newest-inline-protocols");
    let uri = uri.as_str();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let custom = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tua/localInlineCompletion",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": 0, "character": 15},
            "documentVersion": 1,
            "testDelayMs": 100
        }
    });
    let standard = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "textDocument/inlineCompletion",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": 0, "character": 15},
            "context": {"triggerKind": 1}
        }
    });

    assert!(scheduler
        .dispatch(&mut server, custom, Some(1))
        .iter()
        .all(|message| message.get("error").is_none()));
    let deadline = Instant::now() + Duration::from_millis(100);
    while scheduler.speculative_pending_count() != 0 {
        assert!(Instant::now() < deadline, "the custom request should start");
        std::thread::yield_now();
    }
    let output = scheduler.dispatch(&mut server, standard, Some(1));

    assert_eq!(response_with_id(&output, 1)["error"]["code"], -32800);
    let mut results = wait_for_speculative_results(&scheduler, 2).into_iter();
    assert!(scheduler
        .finish(&mut server, results.next().expect("superseded result"))
        .is_empty());
    let output = scheduler.finish(&mut server, results.next().expect("standard result"));
    assert!(response_with_id(&output, 2).get("error").is_none());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn standard_inline_request_rejects_a_result_after_the_document_changes() {
    let (_project, mut server, uri) = adopted_inline_test_document("stale-standard-inline");
    let uri = uri.as_str();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "textDocument/inlineCompletion",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": 0, "character": 15},
            "context": {"triggerKind": 1},
            "testDelayMs": 100
        }
    });

    assert!(scheduler
        .dispatch(&mut server, request, Some(1))
        .iter()
        .all(|message| message.get("error").is_none()));
    let deadline = Instant::now() + Duration::from_millis(100);
    while scheduler.speculative_pending_count() != 0 {
        assert!(
            Instant::now() < deadline,
            "the standard request should start"
        );
        std::thread::yield_now();
    }

    let _ = server.handle_message(did_change(uri, "local value = 2\n", 2));
    let output = scheduler.cancel_stale_document_requests(
        uri,
        server.document_generations.get(uri).copied(),
        server.document_versions.get(uri).copied(),
    );

    assert_eq!(response_with_id(&output, 1)["error"]["code"], -32801);
    let result = wait_for_speculative_results(&scheduler, 1)
        .into_iter()
        .next()
        .expect("cancelled standard request result");
    assert!(scheduler.finish(&mut server, result).is_empty());
}

#[test]
fn malformed_local_inline_request_returns_invalid_params_without_queuing() {
    let mut server = LspServer::default();
    enable_scheduled_local_inline_completion(&mut server);
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let output = scheduler.dispatch(
        &mut server,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tua/localInlineCompletion",
            "params": {"position": {"line": 0, "character": 0}}
        }),
        None,
    );

    assert_eq!(response_with_id(&output, 1)["error"]["code"], -32602);
    assert_eq!(scheduler.in_flight_count(), 0);
    assert_eq!(scheduler.speculative_pending_count(), 0);
}

#[test]
fn disabled_local_inline_request_returns_without_queuing() {
    let uri = "file:///tmp/disabled-inline.tua";
    let mut server = LspServer::default();
    let _ = server.handle_message(did_open(uri, "local value = 1\n"));
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let output = scheduler.dispatch(
        &mut server,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tua/localInlineCompletion",
            "params": {
                "textDocument": {"uri": uri},
                "position": {"line": 0, "character": 15},
                "documentVersion": 1
            }
        }),
        Some(1),
    );

    assert_eq!(response_with_id(&output, 1)["result"]["items"], json!([]));
    assert_eq!(scheduler.in_flight_count(), 0);
    assert_eq!(scheduler.speculative_pending_count(), 0);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn speculative_worker_survives_a_panicking_request() {
    let (_project, mut server, uri) = adopted_inline_test_document("panicking-inline");
    let uri = uri.as_str();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let request = |id, test_panic| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tua/localInlineCompletion",
            "params": {
                "textDocument": {"uri": uri},
                "position": {"line": 0, "character": 15},
                "documentVersion": 1,
                "testPanic": test_panic
            }
        })
    };

    assert!(scheduler
        .dispatch(&mut server, request(1, true), Some(1))
        .iter()
        .all(|message| message.get("error").is_none()));
    let panicked = wait_for_speculative_results(&scheduler, 1)
        .pop()
        .expect("panicking request result");
    let output = scheduler.finish(&mut server, panicked);
    assert_eq!(response_with_id(&output, 1)["error"]["code"], -32603);

    assert!(scheduler
        .dispatch(&mut server, request(2, false), Some(1))
        .iter()
        .all(|message| message.get("error").is_none()));
    let survived = wait_for_speculative_results(&scheduler, 1)
        .pop()
        .expect("surviving request result");
    let output = scheduler.finish(&mut server, survived);
    assert!(response_with_id(&output, 2).get("error").is_none());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn newest_inline_bursts_remain_bounded_until_cancelled_workers_finish() {
    let (_project, mut server, uri) = adopted_inline_test_document("newest-inline-burst");
    let uri = uri.as_str();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let request = |id| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tua/localInlineCompletion",
            "params": {
                "textDocument": {"uri": uri},
                "position": {"line": 0, "character": 15},
                "documentVersion": 1,
                "testDelayMs": 100
            }
        })
    };
    let burst = crate::server::scheduler::MAX_IN_FLIGHT_JOBS * 3;

    for id in 0..burst {
        let output = scheduler.dispatch(&mut server, request(id), Some(1));
        assert!(output.iter().all(|message| {
            message.get("error").is_none() || message["error"]["code"] == -32800
        }));
        assert!(
            scheduler.in_flight_count() <= 1,
            "only the latest speculative request should remain accounted, got {}",
            scheduler.in_flight_count()
        );
        assert!(scheduler.speculative_pending_count() <= 1);
    }
}

#[test]
fn local_inline_requests_respect_global_capacity() {
    let mut server = LspServer::default();
    enable_scheduled_local_inline_completion(&mut server);
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let request = |id: usize| {
        json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tua/localInlineCompletion",
            "params": {
                "textDocument": {"uri": format!("file:///tmp/inline-capacity-{id}.tua")},
                "position": {"line": 0, "character": 0},
                "documentVersion": 1
            }
        })
    };

    for id in 0..crate::server::scheduler::MAX_IN_FLIGHT_JOBS {
        assert!(scheduler
            .dispatch(&mut server, request(id), Some(1))
            .iter()
            .all(|message| message.get("error").is_none()));
    }
    let rejected_id = crate::server::scheduler::MAX_IN_FLIGHT_JOBS;
    let output = scheduler.dispatch(&mut server, request(rejected_id), Some(1));
    assert_eq!(
        response_with_id(&output, rejected_id as u64)["error"]["code"],
        -32000
    );
}

#[test]
fn local_inline_completion_yields_to_menu_completion() {
    let uri = "file:///tmp/inline-priority.tua";
    let source = "local value = 1\n";
    let inline = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tua/localInlineCompletion",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": 0, "character": 15},
            "documentVersion": 1
        }
    });
    let mut messages = std::collections::VecDeque::from([
        inline,
        invoked_completion_request(3, uri, source, "value"),
    ]);

    assert_eq!(
        pop_next_pending_message(&mut messages).unwrap()["method"],
        "textDocument/completion"
    );
    assert_eq!(
        pop_next_pending_message(&mut messages).unwrap()["method"],
        "tua/localInlineCompletion"
    );
}

#[test]
fn speculative_result_barrier_never_holds_edits_or_menu_completion() {
    let uri = "file:///tmp/speculative-priority.tua";
    let source = "local value = 1\n";

    assert!(message_can_wait_for_speculative_result(
        &inlay_hint_request(1, uri, 0, 0, 1, 0,)
    ));
    assert!(!message_can_wait_for_speculative_result(&did_change(
        uri, source, 2,
    )));
    assert!(!message_can_wait_for_speculative_result(
        &invoked_completion_request(2, uri, source, "value")
    ));
    assert!(!message_can_wait_for_speculative_result(&json!({
        "jsonrpc": "2.0",
        "method": "$/cancelRequest",
        "params": {"id": 2}
    })));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn speculative_result_barrier_expires_without_a_worker_result() {
    let (_project, mut server, uri) = adopted_inline_test_document("speculative-timeout");
    let uri = uri.as_str();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tua/localInlineCompletion",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": 0, "character": 15},
            "documentVersion": 1,
            "testDelayMs": 100
        }
    });

    assert!(scheduler
        .dispatch(&mut server, request, Some(1))
        .iter()
        .all(|message| message.get("error").is_none()));
    assert!(scheduler.speculative_has_priority(Instant::now()));
    std::thread::sleep(Duration::from_millis(15));
    assert!(!scheduler.speculative_has_priority(Instant::now()));
}

#[test]
fn speculative_barrier_defers_only_background_adoption() {
    let mut deferred = VecDeque::new();
    let request =
        ServerEvent::RequestFinished(Box::new(scheduler::WorkerResult::test_result(1, false)));
    assert!(defer_background_adoption(request, &mut deferred).is_some());
    assert!(
        deferred.is_empty(),
        "ordinary request results stay responsive"
    );

    let corpus =
        ServerEvent::RequestFinished(Box::new(scheduler::WorkerResult::test_result(2, true)));
    assert!(defer_background_adoption(corpus, &mut deferred).is_none());
    assert_eq!(deferred.len(), 1);
    assert!(take_deferred_background_adoption(&mut deferred, true, true).is_none());
    assert_eq!(
        deferred.len(),
        1,
        "the bounded priority window keeps corpus adoption deferred"
    );
    assert!(take_deferred_background_adoption(&mut deferred, false, true).is_some());
    assert!(
        deferred.is_empty(),
        "idle coordinator drains deferred corpus adoption"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn speculative_result_mailbox_bypasses_a_saturated_event_queue() {
    let (_project, mut server, uri) = adopted_inline_test_document("speculative-saturated-events");
    let uri = uri.as_str();
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let event_fill = event_tx.clone();
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    for id in 0..EVENT_QUEUE_CAPACITY {
        event_fill
            .try_send(ServerEvent::Input(Ok(Some(json!({
                "jsonrpc": "2.0",
                "id": 1000 + id,
                "method": "tua/unknown"
            })))))
            .expect("fixture should fill the event queue exactly");
    }
    let request = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tua/localInlineCompletion",
        "params": {
            "textDocument": {"uri": uri},
            "position": {"line": 0, "character": 15},
            "documentVersion": 1
        }
    });
    assert!(scheduler
        .dispatch(&mut server, request, Some(1))
        .iter()
        .all(|message| message.get("error").is_none()));

    let deadline = Instant::now() + Duration::from_millis(100);
    let result = loop {
        if let Some(result) = scheduler.take_speculative_results().into_iter().next() {
            break result;
        }
        assert!(
            Instant::now() < deadline,
            "speculative result was not published"
        );
        std::thread::yield_now();
    };
    assert_eq!(scheduler.finish(&mut server, result)[0]["id"], 1);
    drop(event_rx);
}

#[test]
fn cancelling_a_coalesced_waiter_restores_request_capacity() {
    let uri = "file:///tmp/coalesced-capacity.tua";
    let mut server = LspServer::default();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());

    for id in 0..crate::server::scheduler::MAX_PENDING_REQUESTS {
        let output = scheduler.dispatch(
            &mut server,
            slow_background_request(id as u64, Some(uri), 1_000),
            None,
        );
        assert!(output.iter().all(|message| message.get("error").is_none()));
    }
    let rejected_id = crate::server::scheduler::MAX_PENDING_REQUESTS as u64;
    let output = scheduler.dispatch(
        &mut server,
        slow_background_request(rejected_id, Some(uri), 1_000),
        None,
    );
    assert_eq!(
        response_with_id(&output, rejected_id)["error"]["code"],
        -32000
    );

    assert_eq!(scheduler.cancel(&json!(0))[0]["error"]["code"], -32800);
    let accepted_id = rejected_id + 1;
    let output = scheduler.dispatch(
        &mut server,
        slow_background_request(accepted_id, Some(uri), 1_000),
        None,
    );
    assert!(output.iter().all(|message| message.get("error").is_none()));
}

#[test]
fn input_backlog_prioritizes_typing_and_completion_messages() {
    let uri = "file:///tmp/backlog-priority.tua";
    let before = "local outside_function = 1\nprint()\n";
    let after = "local outside_function = 1\nprint(o)\n";
    let mut messages = std::collections::VecDeque::from([
        document_symbol_request(2, uri),
        code_lens_request(3, uri),
        hover_request(6, uri, before, "outside_function"),
        document_highlight_request(7, uri, before, "outside_function", 0),
        did_change(uri, after, 2),
        invoked_completion_request(4, uri, after, "print(o"),
        folding_range_request(5, uri),
    ]);

    let first = pop_next_pending_message(&mut messages).expect("first message");
    let second = pop_next_pending_message(&mut messages).expect("second message");
    let third = pop_next_pending_message(&mut messages).expect("third message");

    assert_eq!(first["method"], "textDocument/didChange");
    assert_eq!(second["method"], "textDocument/completion");
    assert_eq!(third["method"], "textDocument/hover");
    assert_eq!(
        first["params"]["contentChanges"][0]["text"], after,
        "the prioritized didChange should carry the latest edited text"
    );
    assert_ne!(
        before, after,
        "the fixture should model a real edit instead of identical text"
    );
}

#[test]
fn asset_inventory_yields_to_typing_and_completion() {
    let uri = "file:///tmp/asset-inventory-priority.tua";
    let after = "local player = image \"assets/player.png\"\np";
    let mut messages = std::collections::VecDeque::from([
        asset_inventory_request(2),
        did_change(uri, after, 2),
        invoked_completion_request(3, uri, after, "p"),
    ]);

    let first = pop_next_pending_message(&mut messages).expect("first message");
    let second = pop_next_pending_message(&mut messages).expect("second message");
    let third = pop_next_pending_message(&mut messages).expect("third message");

    assert_eq!(first["method"], "textDocument/didChange");
    assert_eq!(second["method"], "textDocument/completion");
    assert_eq!(third["method"], "tua/assetInventory");
}

#[test]
fn module_graph_yields_to_typing_and_completion() {
    let uri = "file:///tmp/module-graph-priority.tua";
    let after = "local Player = require(\"player\")\nP";
    let mut messages = std::collections::VecDeque::from([
        module_graph_request(2),
        did_change(uri, after, 2),
        invoked_completion_request(3, uri, after, "P"),
    ]);

    let first = pop_next_pending_message(&mut messages).expect("first message");
    let second = pop_next_pending_message(&mut messages).expect("second message");
    let third = pop_next_pending_message(&mut messages).expect("third message");

    assert_eq!(first["method"], "textDocument/didChange");
    assert_eq!(second["method"], "textDocument/completion");
    assert_eq!(third["method"], "tua/moduleGraph");
}

#[test]
fn ecs_graph_yields_to_typing_and_completion() {
    let uri = "file:///tmp/ecs-graph-priority.tua";
    let after = "local Position = ecs.component(\"Position\", {})\nP";
    let mut messages = std::collections::VecDeque::from([
        ecs_graph_request(2),
        did_change(uri, after, 2),
        invoked_completion_request(3, uri, after, "P"),
    ]);

    let first = pop_next_pending_message(&mut messages).expect("first message");
    let second = pop_next_pending_message(&mut messages).expect("second message");
    let third = pop_next_pending_message(&mut messages).expect("third message");

    assert_eq!(first["method"], "textDocument/didChange");
    assert_eq!(second["method"], "textDocument/completion");
    assert_eq!(third["method"], "tua/ecsGraph");
}

#[test]
fn object_pool_graph_yields_to_typing_and_completion() {
    let uri = "file:///tmp/object-pool-graph-priority.tua";
    let after = "local bullets = objectPool({ create = function() return {} end })\nb";
    let mut messages = std::collections::VecDeque::from([
        object_pool_graph_request(2),
        did_change(uri, after, 2),
        invoked_completion_request(3, uri, after, "b"),
    ]);

    let first = pop_next_pending_message(&mut messages).expect("first message");
    let second = pop_next_pending_message(&mut messages).expect("second message");
    let third = pop_next_pending_message(&mut messages).expect("third message");

    assert_eq!(first["method"], "textDocument/didChange");
    assert_eq!(second["method"], "textDocument/completion");
    assert_eq!(third["method"], "tua/objectPoolGraph");
}

#[test]
fn code_lens_resolution_yields_to_hover() {
    let uri = "file:///tmp/code-lens-hover-priority.tua";
    let source = "local value = 1\n";
    let mut messages = std::collections::VecDeque::from([
        json!({ "jsonrpc": "2.0", "id": 2, "method": "codeLens/resolve", "params": {} }),
        hover_request(3, uri, source, "value"),
    ]);

    let first = pop_next_pending_message(&mut messages).expect("first message");
    let second = pop_next_pending_message(&mut messages).expect("second message");

    assert_eq!(first["method"], "textDocument/hover");
    assert_eq!(second["method"], "codeLens/resolve");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn code_lens_resolution_does_not_share_the_diagnostic_background_lane() {
    let project = TempProject::new("code-lens-lane");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    let uri = &project.uri_for("src/main.tua");
    let output = run_chunked_messages(vec![
        (
            Duration::ZERO,
            vec![
                initialize_with_root(1, project.uri()),
                did_open(uri, "local value = 1\n"),
                slow_background_request(2, None, 300),
            ],
        ),
        (
            Duration::from_millis(50),
            vec![json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "codeLens/resolve",
                "params": {}
            })],
        ),
    ]);

    assert!(
        response_index_with_id(&output, 3) < response_index_with_id(&output, 2),
        "CodeLens resolution must not queue behind diagnostic background work: {output:#?}"
    );
}

#[test]
fn shutdown_does_not_overtake_an_earlier_interactive_request() {
    let uri = "file:///tmp/shutdown-order.tua";
    let source = "local hp: number = 10\n";
    let mut messages = std::collections::VecDeque::from([
        hover_request(3, uri, source, "hp"),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "shutdown" }),
        json!({ "jsonrpc": "2.0", "method": "exit" }),
    ]);

    let first = pop_next_pending_message(&mut messages).expect("first message");
    let second = pop_next_pending_message(&mut messages).expect("second message");

    assert_eq!(first["method"], "textDocument/hover");
    assert_eq!(second["method"], "shutdown");
}
#[test]
fn typing_and_completion_preempt_a_running_background_request() {
    let uri = "file:///tmp/preemptible-completion.tua";
    let before = "local outside_function = 1\n";
    let after = "local outside_function = 1\no";
    let output = run_chunked_messages(vec![
        (
            Duration::ZERO,
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
                did_open(uri, before),
                slow_background_request(2, None, 300),
            ],
        ),
        (
            Duration::from_millis(50),
            vec![
                did_change(uri, after, 2),
                invoked_completion_request(3, uri, after, "\no"),
            ],
        ),
    ]);
    let completion_index = response_index_with_id(&output, 3);
    let slow_index = response_index_with_id(&output, 2);

    assert!(
        completion_index < slow_index,
        "completion should finish before an already-running background request: {output:#?}"
    );
    assert!(response_with_id(&output, 3)["result"]
        .as_array()
        .is_some_and(|items| !items.is_empty()));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn editor_regression_fresh_inlay_hints_preempt_background_after_typing() {
    let uri = "file:///tmp/preemptible-inlay-hints.luau";
    let before = r#"type Player = { hp: number }

local function makePlayer(): Player
  return { hp = 10 }
end
"#;
    let after = r#"type Player = { hp: number }

local function makePlayer(): Player
  return { hp = 10 }
end

local player = makePlayer()
"#;
    let output = run_chunked_messages(vec![
        (
            Duration::ZERO,
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
                did_open(uri, before),
                slow_background_request(2, None, 300),
            ],
        ),
        (
            Duration::from_millis(50),
            vec![
                did_change(uri, after, 2),
                inlay_hint_request(3, uri, 0, 0, after.lines().count(), 0),
            ],
        ),
    ]);
    let inlay_index = response_index_with_id(&output, 3);
    let slow_index = response_index_with_id(&output, 2);
    let hints = response_with_id(&output, 3)["result"]
        .as_array()
        .expect("inlay hints should be an array");

    assert!(
        inlay_index < slow_index,
        "fresh inlay hints should not wait for background refreshes: {output:#?}"
    );
    assert!(
        inlay_hint_labels(hints).contains(&": Player"),
        "inlay hints should describe the latest document version: {hints:#?}"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn request_worker_survives_a_large_incomplete_lua_block() {
    let output = std::thread::Builder::new()
        .name("tua-large-incomplete-test-coordinator".to_owned())
        .stack_size(16 * 1024 * 1024)
        .spawn(|| {
            let uri = "file:///tmp/large-incomplete-block.luau";
            let mut source = String::from(
                "type Player = { hp: number }\n\
                 local player: Player = { hp = 10 }\n\
                 function hurtPlayer(player: Player, damage: number)\n\
                   if player.hp <= 0 then\n",
            );
            for index in 0..900 {
                source.push_str(&format!("local value{index} = {index}\n"));
            }

            let mut server = LspServer::default();
            server.handle_message(did_open(uri, &source));
            server.recent_document_changes.clear();

            let received_input = SharedReceivedInputState::default();
            let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
            let mut scheduler = RequestScheduler::new(event_tx, received_input);
            scheduler.dispatch(
                &mut server,
                inlay_hint_request(2, uri, 0, 0, 1_000, 0),
                Some(1),
            );

            let result = loop {
                match event_rx
                    .recv_timeout(Duration::from_secs(10))
                    .expect("large incomplete request should finish")
                {
                    ServerEvent::RequestFinished(result) => break result,
                    ServerEvent::Input(_)
                    | ServerEvent::SpeculativeReady
                    | ServerEvent::ShadersFinished(_) => continue,
                }
            };

            scheduler.finish(&mut server, *result)
        })
        .expect("test coordinator should start")
        .join()
        .expect("large incomplete request should not overflow");

    assert!(
        response_with_id(&output, 2)["result"].is_array(),
        "inlay hints should return a response for a large incomplete block: {output:#?}"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn did_change_discards_a_stale_background_result() {
    let project = TempProject::new("stale-background");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    let uri = &project.uri_for("src/main.tua");
    let before = "local value = 1\n";
    let after = "local value = 2\n";
    let output = run_chunked_messages(vec![
        (
            Duration::ZERO,
            vec![
                initialize_with_root(1, project.uri()),
                did_open(uri, before),
                slow_background_request(2, Some(uri), 250),
            ],
        ),
        (Duration::from_millis(40), vec![did_change(uri, after, 2)]),
    ]);

    assert_eq!(response_with_id(&output, 2)["error"]["code"], -32801);
    assert!(!output
        .iter()
        .any(|message| message["id"] == 2 && message.get("result").is_some()));
}
#[test]
fn in_flight_protocol_diagnostics_are_discarded_after_dependency_close() {
    let temp = TempProject::new("in-flight-protocol-diagnostics-close");
    temp.write("tua.toml", "source = \"src\"\n");
    let compatible = "export protocol Updatable {\n  update(dt: number): nil\n}\n";
    let incompatible = "export protocol Updatable {\n  update(dt: string): nil\n}\n";
    temp.write("src/contracts.tua", compatible);
    let actors = r#"import type { Updatable } from "./contracts"
final class Particle implements Updatable {
  update(dt: number): nil {}
}
"#;
    temp.write("src/actors.tua", actors);
    let contracts_uri = temp.uri_for("src/contracts.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_root(1, temp.uri()));
    server.handle_message(did_open(&contracts_uri, compatible));
    server.handle_message(did_open(&actors_uri, actors));
    server.drain_all_pending_slow_diagnostics();

    server.handle_message(did_change(&contracts_uri, incompatible, 2));
    server.handle_message(did_change(&actors_uri, actors, 2));
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let dispatch_at = Instant::now() + Duration::from_secs(1);
    let mut dispatched = 0;
    while scheduler.dispatch_due_slow_diagnostic(&mut server, dispatch_at) {
        dispatched += 1;
    }
    assert!(
        dispatched > 0,
        "the incompatible overlay should dispatch work"
    );

    // Wait for workers to compute against the incompatible overlay, but hold
    // their results until after the contract document is closed.
    let mut results = Vec::new();
    for _ in 0..dispatched {
        let ServerEvent::RequestFinished(result) = event_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("each diagnostics worker should finish")
        else {
            panic!("expected a diagnostics worker result");
        };
        results.push(*result);
    }

    assert!(
        results.iter().any(|result| {
            result.test_response()["result"]
                .as_array()
                .is_some_and(|diagnostics| {
                    diagnostics.iter().any(|diagnostic| {
                        diagnostic["code"] == "TL1008"
                            && diagnostic["message"].as_str().is_some_and(|message| {
                                message.contains("Particle.update")
                                    && message.contains("does not satisfy protocol")
                            })
                    })
                })
        }),
        "at least one captured result must contain the stale conformance diagnostic"
    );

    server.handle_message(did_close(&contracts_uri));
    let mut publications = results
        .into_iter()
        .flat_map(|result| scheduler.finish(&mut server, result))
        .collect::<Vec<_>>();

    let retry_at = server
        .next_slow_diagnostics_due()
        .expect("stale project diagnostics should be requeued against the current snapshot");
    let mut retried = 0;
    while scheduler.dispatch_due_slow_diagnostic(&mut server, retry_at + Duration::from_secs(1)) {
        retried += 1;
    }
    assert_eq!(retried, 1, "only the still-open consumer should be retried");
    for _ in 0..retried {
        let ServerEvent::RequestFinished(result) = event_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the refreshed diagnostics worker should finish")
        else {
            panic!("expected a refreshed diagnostics worker result");
        };
        assert!(
            result.test_response()["result"]
                .as_array()
                .is_some_and(|diagnostics| diagnostics.iter().all(|diagnostic| {
                    diagnostic["code"] != "TL1008"
                        || !diagnostic["message"].as_str().is_some_and(|message| {
                            message.contains("Particle.update")
                                && message.contains("does not satisfy protocol")
                        })
                })),
            "the retry must analyze the restored on-disk contract"
        );
        publications.extend(scheduler.finish(&mut server, *result));
    }

    assert!(
        publications.iter().all(|publication| {
            publication["params"]["uri"] != actors_uri
                || publication["params"]["diagnostics"]
                    .as_array()
                    .is_some_and(|diagnostics| {
                        diagnostics.iter().all(|diagnostic| {
                            diagnostic["code"] != "TL1008"
                                || !diagnostic["message"].as_str().is_some_and(|message| {
                                    message.contains("Particle.update")
                                        && message.contains("does not satisfy protocol")
                                })
                        })
                    })
        }),
        "diagnostics computed from the closed overlay must be discarded: {publications:#?}"
    );
}

#[test]
fn in_flight_protocol_diagnostics_are_retried_after_dependency_edit() {
    let temp = TempProject::new("in-flight-protocol-diagnostics-edit");
    temp.write("tua.toml", "source = \"src\"\n");
    let first_contract = "export protocol Updatable {\n  update(dt: string): nil\n}\n";
    let latest_contract = "export protocol Updatable {\n  update(dt: boolean): nil\n}\n";
    temp.write("src/contracts.tua", first_contract);
    let actors = r#"import type { Updatable } from "./contracts"
final class Particle implements Updatable {
  update(dt: number): nil {}
}
"#;
    temp.write("src/actors.tua", actors);
    let contracts_uri = temp.uri_for("src/contracts.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_root(1, temp.uri()));
    server.handle_message(did_open(&contracts_uri, first_contract));
    server.handle_message(did_open(&actors_uri, actors));
    server.drain_all_pending_slow_diagnostics();

    server.handle_message(did_change(&contracts_uri, first_contract, 2));
    server.handle_message(did_change(&actors_uri, actors, 2));
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let dispatch_at = Instant::now() + Duration::from_secs(1);
    let mut dispatched = 0;
    while scheduler.dispatch_due_slow_diagnostic(&mut server, dispatch_at) {
        dispatched += 1;
    }
    assert!(
        dispatched > 0,
        "the first incompatible overlay should dispatch work"
    );

    let mut results = Vec::new();
    for _ in 0..dispatched {
        let ServerEvent::RequestFinished(result) = event_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("each diagnostics worker should finish")
        else {
            panic!("expected a diagnostics worker result");
        };
        results.push(*result);
    }
    let stale_message = results
        .iter()
        .flat_map(|result| {
            result.test_response()["result"]
                .as_array()
                .into_iter()
                .flatten()
        })
        .find(|diagnostic| {
            diagnostic["code"] == "TL1008"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("Particle.update"))
        })
        .and_then(|diagnostic| diagnostic["message"].as_str())
        .expect("the captured result should contain the first contract mismatch")
        .to_owned();

    // Change the dependency after workers have captured the first mismatch.
    // The old result must not publish, and retry must analyze this latest
    // contract even though the consumer itself has not changed.
    server.handle_message(did_change(&contracts_uri, latest_contract, 3));
    let publications = results
        .into_iter()
        .flat_map(|result| scheduler.finish(&mut server, result))
        .collect::<Vec<_>>();
    assert!(
        publications.iter().all(|publication| {
            publication["params"]["uri"] != actors_uri
                || publication["params"]["diagnostics"]
                    .as_array()
                    .is_some_and(|diagnostics| {
                        diagnostics.iter().all(|diagnostic| {
                            diagnostic["code"] != "TL1008"
                                || !diagnostic["message"]
                                    .as_str()
                                    .is_some_and(|message| message.contains("Particle.update"))
                        })
                    })
        }),
        "a result based on the first contract must not publish: {publications:#?}"
    );

    let retry_at = server
        .next_slow_diagnostics_due()
        .expect("the still-open consumer should be queued against the latest snapshot");
    let mut retried = 0;
    while scheduler.dispatch_due_slow_diagnostic(&mut server, retry_at + Duration::from_secs(1)) {
        retried += 1;
    }
    assert!(retried >= 1, "fresh diagnostics work should be dispatched");
    let mut fresh_diagnostics = Vec::new();
    for _ in 0..retried {
        let ServerEvent::RequestFinished(result) = event_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("each refreshed diagnostics worker should finish")
        else {
            panic!("expected a refreshed diagnostics worker result");
        };
        fresh_diagnostics.extend(
            result.test_response()["result"]
                .as_array()
                .into_iter()
                .flatten()
                .cloned(),
        );
        scheduler.finish(&mut server, *result);
    }
    let fresh_message = fresh_diagnostics
        .iter()
        .find(|diagnostic| {
            diagnostic["code"] == "TL1008"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("Particle.update"))
        })
        .and_then(|diagnostic| diagnostic["message"].as_str())
        .expect("the latest contract should still reject Particle.update");
    assert_ne!(
        fresh_message, stale_message,
        "the retry must report the changed boolean requirement, not the stale string requirement"
    );
    assert!(
        fresh_message.contains("boolean"),
        "the retried diagnostic should describe the latest requirement: {fresh_message}"
    );
}

#[test]
fn in_flight_protocol_diagnostics_are_retried_after_dependency_delete() {
    let temp = TempProject::new("in-flight-protocol-diagnostics-delete");
    temp.write("tua.toml", "source = \"src\"\n");
    let incompatible = "export protocol Updatable {\n  update(dt: string): nil\n}\n";
    temp.write("src/contracts.tua", incompatible);
    let actors = r#"import type { Updatable } from "./contracts"
final class Particle implements Updatable {
  update(dt: number): nil {}
}
"#;
    temp.write("src/actors.tua", actors);
    let contracts_uri = temp.uri_for("src/contracts.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_root(1, temp.uri()));
    server.handle_message(did_open(&actors_uri, actors));
    server.drain_all_pending_slow_diagnostics();

    server.handle_message(did_change(&actors_uri, actors, 2));
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let dispatch_at = Instant::now() + Duration::from_secs(1);
    assert!(scheduler.dispatch_due_slow_diagnostic(&mut server, dispatch_at));
    let ServerEvent::RequestFinished(stale_result) = event_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the dependent diagnostics worker should finish")
    else {
        panic!("expected a diagnostics worker result");
    };
    assert!(
        stale_result.test_response()["result"]
            .as_array()
            .is_some_and(|diagnostics| diagnostics.iter().any(|diagnostic| {
                diagnostic["code"] == "TL1008"
                    && diagnostic["message"]
                        .as_str()
                        .is_some_and(|message| message.contains("Particle.update"))
            })),
        "the captured result should contain the old conformance mismatch"
    );

    temp.remove("src/contracts.tua");
    let deletion_publications = server
        .handle_message(watched_files_changed([(&contracts_uri, 3)]))
        .unwrap_or_default();
    assert!(deletion_publications.iter().any(|publication| {
        publication["params"]["uri"] == actors_uri
            && publication["params"]["diagnostics"]
                .as_array()
                .is_some_and(|diagnostics| {
                    diagnostics.iter().any(|diagnostic| diagnostic["code"] == "TL4002")
                        && diagnostics.iter().all(|diagnostic| diagnostic["code"] != "TL1008")
                })
    }), "deletion should immediately replace conformance errors with the missing-import diagnostic: {deletion_publications:#?}");

    let stale_publications = scheduler.finish(&mut server, *stale_result);
    assert!(
        stale_publications.iter().all(|publication| {
            publication["params"]["uri"] != actors_uri
                || publication["params"]["diagnostics"]
                    .as_array()
                    .is_some_and(|diagnostics| {
                        diagnostics.iter().all(|diagnostic| diagnostic["code"] != "TL1008")
                    })
        }),
        "the pre-deletion result must not restore a stale conformance diagnostic: {stale_publications:#?}"
    );

    let retry_at = server
        .next_slow_diagnostics_due()
        .expect("the still-open consumer should be retried after dependency deletion");
    assert!(scheduler.dispatch_due_slow_diagnostic(&mut server, retry_at + Duration::from_secs(1)));
    let ServerEvent::RequestFinished(fresh_result) = event_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the refreshed diagnostics worker should finish")
    else {
        panic!("expected a refreshed diagnostics worker result");
    };
    let fresh_diagnostics = fresh_result.test_response()["result"]
        .as_array()
        .expect("diagnostics worker should return a diagnostics array");
    assert!(fresh_diagnostics
        .iter()
        .any(|diagnostic| diagnostic["code"] == "TL4002"));
    assert!(fresh_diagnostics
        .iter()
        .all(|diagnostic| diagnostic["code"] != "TL1008"));
    scheduler.finish(&mut server, *fresh_result);
}

#[test]
fn in_flight_protocol_diagnostics_are_retried_after_dependency_create() {
    let temp = TempProject::new("in-flight-protocol-diagnostics-create");
    temp.write("tua.toml", "source = \"src\"\n");
    let created_contract = "export protocol Updatable {\n  update(dt: string): nil\n}\n";
    let actors = r#"import type { Updatable } from "./contracts"
final class Particle implements Updatable {
  update(dt: number): nil {}
}
"#;
    temp.write("src/actors.tua", actors);
    let contracts_uri = temp.uri_for("src/contracts.tua");
    let actors_uri = temp.uri_for("src/actors.tua");
    let mut server = LspServer::default();
    server.handle_message(initialize_with_root(1, temp.uri()));
    server.handle_message(did_open(&actors_uri, actors));
    server.drain_all_pending_slow_diagnostics();

    server.handle_message(did_change(&actors_uri, actors, 2));
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let dispatch_at = Instant::now() + Duration::from_secs(1);
    assert!(scheduler.dispatch_due_slow_diagnostic(&mut server, dispatch_at));
    let ServerEvent::RequestFinished(stale_result) = event_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the dependent diagnostics worker should finish")
    else {
        panic!("expected a diagnostics worker result");
    };
    assert!(
        stale_result.test_response()["result"]
            .as_array()
            .is_some_and(|diagnostics| diagnostics.iter().any(|diagnostic| {
                diagnostic["code"] == "TL4002"
                    && diagnostic["message"]
                        .as_str()
                        .is_some_and(|message| message.contains("contracts"))
            })),
        "the captured result should contain the old missing-import diagnostic"
    );

    temp.write("src/contracts.tua", created_contract);
    let create_publications = server
        .handle_message(watched_files_changed([(&contracts_uri, 1)]))
        .unwrap_or_default();
    assert!(create_publications.iter().any(|publication| {
        publication["params"]["uri"] == actors_uri
            && publication["params"]["diagnostics"]
                .as_array()
                .is_some_and(|diagnostics| {
                    diagnostics.iter().any(|diagnostic| {
                        diagnostic["code"] == "TL1008"
                            && diagnostic["message"].as_str().is_some_and(|message| {
                                message.contains("Particle.update")
                            })
                    }) && diagnostics.iter().all(|diagnostic| diagnostic["code"] != "TL4002")
                })
    }), "creation should resolve the import and report the actual protocol mismatch: {create_publications:#?}");

    let stale_publications = scheduler.finish(&mut server, *stale_result);
    assert!(
        stale_publications.iter().all(|publication| {
            publication["params"]["uri"] != actors_uri
                || publication["params"]["diagnostics"]
                    .as_array()
                    .is_some_and(|diagnostics| {
                        diagnostics.iter().all(|diagnostic| diagnostic["code"] != "TL4002")
                    })
        }),
        "the pre-creation result must not restore a stale missing-import diagnostic: {stale_publications:#?}"
    );

    let retry_at = server
        .next_slow_diagnostics_due()
        .expect("the still-open consumer should be retried after dependency creation");
    assert!(scheduler.dispatch_due_slow_diagnostic(&mut server, retry_at + Duration::from_secs(1)));
    let ServerEvent::RequestFinished(fresh_result) = event_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the refreshed diagnostics worker should finish")
    else {
        panic!("expected a refreshed diagnostics worker result");
    };
    let fresh_diagnostics = fresh_result.test_response()["result"]
        .as_array()
        .expect("diagnostics worker should return a diagnostics array");
    assert!(fresh_diagnostics.iter().any(|diagnostic| {
        diagnostic["code"] == "TL1008"
            && diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("Particle.update"))
    }));
    assert!(fresh_diagnostics
        .iter()
        .all(|diagnostic| diagnostic["code"] != "TL4002"));
    scheduler.finish(&mut server, *fresh_result);
}

#[test]
fn cancel_request_cancels_a_running_analysis_request() {
    let output = run_chunked_messages(vec![
        (
            Duration::ZERO,
            vec![
                json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
                slow_background_request(2, None, 250),
            ],
        ),
        (
            Duration::from_millis(40),
            vec![json!({
                "jsonrpc": "2.0",
                "method": "$/cancelRequest",
                "params": { "id": 2 }
            })],
        ),
    ]);

    assert_eq!(response_with_id(&output, 2)["error"]["code"], -32800);
    assert!(!output
        .iter()
        .any(|message| message["id"] == 2 && message.get("result").is_some()));
}
#[test]
fn duplicate_background_requests_share_one_worker_job() {
    let uri = "file:///tmp/coalesced-background.tua";
    let output = run_messages(vec![
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        did_open(uri, "local value = 1\n"),
        slow_background_request(2, Some(uri), 40),
        slow_background_request(3, Some(uri), 40),
    ]);

    let first = &response_with_id(&output, 2)["result"];
    let second = &response_with_id(&output, 3)["result"];

    assert_eq!(first["slow"], true);
    assert_eq!(
        first, second,
        "coalesced requests should share one execution"
    );
}
#[test]
fn a_new_duplicate_does_not_join_a_cancelled_worker_job() {
    let uri = "file:///tmp/retry-cancelled-background.tua";
    let mut server = LspServer::default();
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    let _ = server.handle_message(did_open(uri, "local value = 1\n"));

    assert!(scheduler
        .dispatch(&mut server, slow_background_request(2, Some(uri), 0), None)
        .is_empty());
    // Keep worker results queued until cancellation and redispatch have run.
    // Sleeping between protocol chunks lets a busy host complete the first
    // request before it reads cancellation, which is a valid but unrelated case.
    let mut output = scheduler.cancel(&json!(2));
    assert_eq!(response_with_id(&output, 2)["error"]["code"], -32800);
    assert!(scheduler
        .dispatch(&mut server, slow_background_request(3, Some(uri), 0), None)
        .is_empty());
    assert_eq!(scheduler.in_flight_count(), 2, "retry needs its own job");

    for _ in 0..2 {
        let ServerEvent::RequestFinished(result) = event_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("both worker jobs should finish")
        else {
            panic!("expected a worker result");
        };
        output.extend(scheduler.finish(&mut server, *result));
    }
    assert_eq!(response_with_id(&output, 3)["result"]["slow"], true);
    assert_eq!(
        output.iter().filter(|message| message["id"] == 2).count(),
        1
    );
}
#[test]
fn active_typing_backlog_uses_fast_background_responses() {
    let mut server = TestServer::new();
    let uri = "file:///tmp/background-fast-response.tua";
    let before = "local value = 1\nprint(value)\n";
    let after = "local value = 1\nprint(value)\nlocal next = value\n";

    server.send(initialize_with_trace_options(
        1,
        json!({
            "trace": {
                "server": "messages"
            },
            "logVerbosity": "debug"
        }),
    ));
    server.send(did_open(uri, before));
    server.send(did_change(uri, after, 2));

    server.server.input_backlog_active = true;
    server.send_without_drain(document_symbol_request(3, uri));
    server.server.input_backlog_active = false;

    assert_eq!(response_with_id(server.output(), 3)["result"], json!([]));
    assert!(server.output().iter().any(|message| {
        message["method"] == "window/logMessage"
            && message["params"]["message"]
                .as_str()
                .is_some_and(|message| {
                    message.contains("tua background request fast response during input backlog")
                        && message.contains("method=textDocument/documentSymbol")
                        && message.contains("sinceChangeMs=")
                })
    }));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn active_typing_backlog_keeps_inlay_hint_responses() {
    let mut server = TestServer::new();
    let uri = "file:///tmp/background-inlay-hints.luau";
    let before = r#"type Player = { hp: number }

local function makePlayer(): Player
  return { hp = 10 }
end
"#;
    let after = r#"type Player = { hp: number }

local function makePlayer(): Player
  return { hp = 10 }
end

local player = makePlayer()
"#;

    server.send(initialize_with_trace_options(
        1,
        json!({
            "trace": {
                "server": "messages"
            },
            "logVerbosity": "debug"
        }),
    ));
    server.send(did_open(uri, before));
    server.send(did_change(uri, after, 2));

    server.server.input_backlog_active = true;
    server.send_without_drain(inlay_hint_request(3, uri, 0, 0, after.lines().count(), 0));
    server.server.input_backlog_active = false;

    let hints = response_with_id(server.output(), 3)["result"]
        .as_array()
        .expect("inlay hints should be an array");

    assert!(
        inlay_hint_labels(hints).contains(&": Player"),
        "inlay hints should not be replaced by the active-edit empty response: {hints:#?}"
    );
    assert!(!server.output().iter().any(|message| {
        message["method"] == "window/logMessage"
            && message["params"]["message"]
                .as_str()
                .is_some_and(|message| {
                    message.contains("tua background request fast response during input backlog")
                        && message.contains("method=textDocument/inlayHint")
                })
    }));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn current_file_requests_do_not_force_project_snapshot() {
    let temp = TempProject::new("current-file-native-structure");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let main_uri = &temp.uri_for("src/main.tua");
    let other_uri = &temp.uri_for("src/other.luau");
    let main = r#"type Player = { hp: number }
local function spawn()
end
"#;
    let other = "local other: number = 2\n";
    temp.write("src/main.tua", main);
    temp.write("src/other.luau", other);
    let mut server = TestServer::new();

    for message in [
        initialize_with_pull_diagnostics(1, temp.uri(), false),
        did_open(main_uri, main),
        did_open(other_uri, other),
        cache_stats_request(2),
        document_symbol_request(3, main_uri),
        cache_stats_request(4),
        semantic_tokens_request(5, main_uri),
        cache_stats_request(6),
    ] {
        server.send_without_drain(message);
    }

    let before = &response_with_id(server.output(), 2)["result"];
    let after = &response_with_id(server.output(), 6)["result"];
    for key in ["parse", "hir", "typeEnvironment"] {
        assert_eq!(before[key], after[key], "{key}");
    }
    assert!(response_with_id(server.output(), 3)["result"]
        .as_array()
        .is_some_and(|symbols| symbols.iter().any(|symbol| symbol["name"] == "spawn")));
    assert!(response_with_id(server.output(), 5)["result"]["data"]
        .as_array()
        .is_some_and(|tokens| !tokens.is_empty()));
    let path = crate::server::uri::path_from_uri(main_uri);
    let mut checked_active_file = false;
    for id in [4, 6] {
        let metrics = &response_with_id(server.output(), id)["result"]["nativeLuau"]["sessions"];
        for session in metrics.as_object().unwrap().values() {
            let checked = session["metrics"]["checkedModules"].as_array().unwrap();
            assert!(
                checked.iter().all(|module| *module == json!(path)),
                "{checked:?}"
            );
            checked_active_file |= !checked.is_empty();
        }
    }
    assert!(checked_active_file);
}
#[test]
fn did_open_queues_slow_diagnostics_without_forcing_project_snapshot() {
    let main_uri = "file:///tmp/did-open-fast-main.tua";
    let other_uri = "file:///tmp/did-open-fast-other.tua";
    let mut server = TestServer::new();

    server.send_without_drain(did_open(main_uri, "local main: number = 1\n"));
    server.send_without_drain(did_open(other_uri, "local other: number = 2\n"));
    server.send_without_drain(cache_stats_request(2));

    let before = &response_with_id(server.output(), 2)["result"];

    assert_eq!(before["parse"]["misses"].as_u64(), Some(0));
    assert!(server.next_slow_diagnostics_due().is_some());

    server.drain_due_diagnostics(
        server
            .next_slow_diagnostics_due()
            .expect("slow diagnostics should be queued"),
    );
    server.send_without_drain(cache_stats_request(3));

    let after = &response_with_id(server.output(), 3)["result"];

    assert_eq!(after["parse"]["misses"].as_u64(), Some(2));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn unmarked_stock_workspace_does_not_schedule_legacy_warming() {
    let temp = TempProject::new("stock-no-legacy-warm");
    let config = "source = 'src'\n";
    let stock = "local count = 7\nprint(count)\n";
    let legacy = "final class Player { health: number = 100 }\n";
    temp.write("tua.toml", config);
    temp.write("src/main.lua", stock);
    temp.write("src/old.tua", legacy);
    let stock_uri = temp.uri_for("src/main.lua");
    let old_uri = temp.uri_for("src/old.tua");
    let config_uri = temp.uri_for("tua.toml");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    assert!(!server.server.workspace_warm_stats().enabled);

    server.send(did_open(&stock_uri, stock));
    server.send(did_open(&old_uri, legacy));
    server.send(did_open(&config_uri, config));
    server.send(did_change(
        &config_uri,
        "source = 'src'\n# Keep stock Lua\n",
        2,
    ));
    assert!(!server.server.workspace_warm_stats().enabled);
    assert_eq!(
        diagnostic_codes(&last_published_diagnostics(server.output(), &old_uri)),
        ["TL3001"]
    );

    server.send(hover_request(2, &stock_uri, stock, "count)\n"));
    assert_hover_contains(server.output(), 2, "count: number");
    server.send(cache_stats_request(3));
    let warm = &response_with_id(server.output(), 3)["result"]["workspaceWarm"];
    assert_eq!(warm["discovered"], 0);
    assert_eq!(warm["warmed"], 0);
    assert_eq!(warm["snapshotReadyRevision"], Value::Null);
}

#[test]
#[cfg(not(feature = "luau-migration-spike"))]
fn workspace_warm_queue_prioritizes_an_open_file() {
    let temp = TempProject::new("warm-open-priority");
    let main_source = "local main: number = 1\n";

    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", main_source);
    temp.write("src/other.tua", "local other: number = 2\n");

    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main_source));

    let work = server
        .server
        .take_next_workspace_warm_work()
        .expect("open file should be queued for warming");

    match work {
        WorkspaceWarmWork::Files { files, .. } => {
            assert_eq!(files[0].0, temp.path.join("src/main.tua"));
            assert_eq!(files[0].1, tua_core::AnalysisWarmPriority::High);
        }
        WorkspaceWarmWork::Snapshot { .. } => panic!("files must warm before the snapshot"),
    }
}

#[test]
fn project_pattern_corpus_is_disabled_until_explicitly_enabled() {
    let temp = TempProject::new("pattern-disabled");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "print(value)\n");
    let mut server = TestServer::new();

    server.send_without_drain(initialize_with_root(1, temp.uri()));

    assert!(!server.server.pattern_corpus.enabled);
    assert!(server.server.pattern_corpus.pending.is_empty());
    assert!(server
        .server
        .take_next_pattern_corpus_work(Instant::now() + Duration::from_secs(1))
        .is_none());
}

#[test]
fn disabling_project_patterns_publishes_empty_and_queues_storage_for_background_drop() {
    let temp = TempProject::new("pattern-disable-clears");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "draw(player,score)\n");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server.server);
    let work = server
        .server
        .take_next_pattern_corpus_work(Instant::now() + Duration::from_secs(1))
        .expect("enabled corpus should queue a file build");
    finish_pattern_work(&mut server.server, work);
    assert_eq!(
        server.server.analysis.project_pattern_corpus_stats().files,
        1
    );
    let populated_bytes = server
        .server
        .analysis
        .project_pattern_corpus_stats()
        .approximate_bytes;

    server.send_without_drain(did_change_configuration(json!({
        "completion": {
            "inline": {
                "enabled": true,
                "sources": {"project": false}
            }
        }
    })));

    assert_eq!(
        server.server.analysis.project_pattern_corpus_stats().files,
        0,
        "disabling must publish an empty corpus immediately"
    );
    server.send(cache_stats_request(88));
    let stats = &response_with_id(server.output(), 88)["result"];
    assert!(
        stats["patternCorpus"]["approximateBytes"]
            .as_u64()
            .is_some_and(|bytes| bytes < populated_bytes as u64),
        "only the fixed empty-corpus overhead should remain published"
    );
    assert_eq!(stats["patternCorpus"]["disposalsQueued"], 1);
    let disposal = server
        .server
        .take_next_pattern_corpus_work(Instant::now())
        .expect("retired storage should be queued for a background drop");
    assert!(matches!(
        disposal.operation,
        PatternCorpusOperation::Dispose(_)
    ));
}

#[test]
fn project_pattern_edits_are_debounced_and_coalesced_without_building() {
    let temp = TempProject::new("pattern-coalesce");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "print(first)\n");
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server.server);
    server.server.pattern_corpus.pending.clear();

    let first = Instant::now();
    server.send_without_drain(did_open(&uri, "print(first)\n"));
    let first_due = server
        .server
        .next_pattern_corpus_due()
        .expect("queued open");
    assert!(first_due >= first + PATTERN_CORPUS_REBUILD_DEBOUNCE);

    server.send_without_drain(did_change(&uri, "print(second)\n", 2));
    let second_due = server
        .server
        .next_pattern_corpus_due()
        .expect("queued edit");
    assert!(second_due >= first_due);
    assert_eq!(server.server.pattern_corpus.pending.len(), 1);
    assert!(server
        .server
        .take_next_pattern_corpus_work(second_due - Duration::from_millis(1))
        .is_none());
    assert_eq!(
        server.server.analysis.project_pattern_corpus_stats().files,
        0
    );
    assert!(server
        .server
        .pattern_corpus
        .pending
        .contains_key(&temp.path.join("src/main.tua")));
}

#[test]
fn project_pattern_adoption_rejects_an_edited_file_and_keeps_fresh_files() {
    let temp = TempProject::new("pattern-stale-partial");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "print(main_value)\n");
    temp.write("src/other.tua", "print(other_value)\n");
    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server.server);

    let work = server
        .server
        .take_next_pattern_corpus_work(Instant::now() + Duration::from_secs(1))
        .expect("initial corpus work");
    server.send_without_drain(did_open(&main_uri, "print(changed_value)\n"));
    finish_pattern_work(&mut server.server, work);

    let stats = server.server.analysis.project_pattern_corpus_stats();
    assert_eq!(server.server.pattern_corpus.stale, 1);
    assert_eq!(stats.files, 1, "the unchanged file should still be adopted");
    assert!(server
        .server
        .pattern_corpus
        .pending
        .contains_key(&temp.path.join("src/main.tua")));
}

#[test]
fn project_pattern_generation_change_rejects_the_whole_old_batch() {
    let temp = TempProject::new("pattern-generation");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "print(value)\n");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server.server);
    let old = server
        .server
        .take_next_pattern_corpus_work(Instant::now() + Duration::from_secs(1))
        .expect("initial corpus work");

    server.server.reset_pattern_corpus_queue();
    finish_pattern_work(&mut server.server, old);

    assert_eq!(server.server.pattern_corpus.generation_rejections, 1);
    assert_eq!(
        server.server.analysis.project_pattern_corpus_stats().files,
        0
    );
}

#[test]
fn project_pattern_remerge_builds_in_background_and_adopts_when_current() {
    let temp = TempProject::new("pattern-remerge");
    temp.write("tua.toml", "source = \"src\"\n");
    for index in 0..32 {
        temp.write(
            &format!("src/module_{index:02}.tua"),
            &format!("print(value_{index})\n"),
        );
    }
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server.server);
    let due = Instant::now() + Duration::from_secs(1);
    for _ in 0..2 {
        let work = server
            .server
            .take_next_pattern_corpus_work(due)
            .expect("file build batch");
        finish_pattern_work(&mut server.server, work);
    }

    assert!(server.server.pattern_corpus.remerge_pending);
    assert_eq!(
        server
            .server
            .analysis
            .project_pattern_corpus_stats()
            .overlay_files,
        32
    );
    let remerge = server
        .server
        .take_next_pattern_corpus_work(due)
        .expect("background remerge work");
    finish_remerge_work(&mut server.server, remerge);

    let stats = server.server.analysis.project_pattern_corpus_stats();
    assert_eq!(server.server.pattern_corpus.remerges, 1);
    assert_eq!(stats.base_files, 32);
    assert_eq!(stats.overlay_files, 0);
}

#[test]
fn project_pattern_remerge_rejects_a_source_changed_during_build() {
    let temp = TempProject::new("pattern-remerge-stale");
    temp.write("tua.toml", "source = \"src\"\n");
    for index in 0..32 {
        temp.write(
            &format!("src/module_{index:02}.tua"),
            &format!("print(value_{index})\n"),
        );
    }
    let changed_uri = temp.uri_for("src/module_00.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server.server);
    let due = Instant::now() + Duration::from_secs(1);
    for _ in 0..2 {
        let work = server
            .server
            .take_next_pattern_corpus_work(due)
            .expect("file build batch");
        finish_pattern_work(&mut server.server, work);
    }
    let remerge = server
        .server
        .take_next_pattern_corpus_work(due)
        .expect("background remerge work");
    server.send_without_drain(did_open(&changed_uri, "print(changed)\n"));
    finish_remerge_work(&mut server.server, remerge);

    assert_eq!(server.server.pattern_corpus.remerges, 0);
    assert_eq!(server.server.pattern_corpus.remerge_rejections, 1);
    assert_eq!(
        server
            .server
            .analysis
            .project_pattern_corpus_stats()
            .overlay_files,
        32
    );
}

#[test]
fn deleting_a_project_pattern_source_publishes_a_tombstone() {
    let temp = TempProject::new("pattern-delete");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "print(value)\n");
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server.server);
    let work = server
        .server
        .take_next_pattern_corpus_work(Instant::now() + Duration::from_secs(1))
        .expect("initial corpus work");
    finish_pattern_work(&mut server.server, work);
    assert_eq!(
        server.server.analysis.project_pattern_corpus_stats().files,
        1
    );

    temp.remove("src/main.tua");
    server.send_without_drain(watched_files_changed([(&uri, 3)]));

    let stats = server.server.analysis.project_pattern_corpus_stats();
    assert_eq!(stats.files, 0);
    assert_eq!(stats.tombstones, 1);
}

#[test]
fn project_pattern_worker_does_not_consume_client_request_capacity() {
    let temp = TempProject::new("pattern-contention");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "local value = 1\nvalue\n");
    let uri = temp.uri_for("src/main.tua");
    let mut server = LspServer::default();
    let _ = server.handle_message(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server);
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());

    assert!(
        scheduler.dispatch_due_pattern_corpus(&mut server, Instant::now() + Duration::from_secs(1))
    );
    let output = scheduler.dispatch(
        &mut server,
        invoked_completion_request(99, &uri, "local value = 1\nvalue\n", "value"),
        None,
    );

    assert!(output.iter().all(|message| message.get("error").is_none()));
}

#[test]
fn project_pattern_generation_change_cancels_background_work_between_files() {
    let temp = TempProject::new("pattern-cancel-generation");
    temp.write("tua.toml", "source = \"src\"\n");
    for index in 0..PATTERN_CORPUS_BATCH_SIZE {
        temp.write(
            &format!("src/module_{index}.tua"),
            &format!("print(value_{index})\n"),
        );
    }
    let mut server = LspServer::default();
    let _ = server.handle_message(initialize_with_root(1, temp.uri()));
    enable_project_pattern_corpus(&mut server);
    let generation = server.pattern_corpus.generation;
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());
    assert!(
        scheduler.dispatch_due_pattern_corpus(&mut server, Instant::now() + Duration::from_secs(1))
    );

    server.reset_pattern_corpus_queue();
    scheduler.cancel_stale_pattern_corpus(server.pattern_corpus.generation);

    assert!(scheduler.pattern_corpus_job_is_cancelled(generation));
    scheduler.abandon_internal_background();
}

#[test]
fn idle_server_builds_and_reports_the_project_pattern_corpus() {
    let temp = TempProject::new("pattern-idle-integration");
    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "print(first)\nprint(sec");
    temp.write("src/other.lua", "print(other)\n");

    let output = run_chunked_messages(vec![
        (
            Duration::ZERO,
            vec![
                initialize_with_root(1, temp.uri()),
                did_change_configuration(json!({
                    "completion": {
                        "inline": {
                            "enabled": true,
                            "sources": {"project": true}
                        }
                    }
                })),
            ],
        ),
        (Duration::from_millis(750), vec![cache_stats_request(100)]),
    ]);
    let corpus = &response_with_id(&output, 100)["result"]["patternCorpus"];

    assert_eq!(corpus["enabled"], true);
    assert_eq!(corpus["queued"].as_u64(), Some(0));
    assert_eq!(corpus["inFlight"].as_u64(), Some(0));
    assert_eq!(corpus["filesBuilt"].as_u64(), Some(2));
    assert_eq!(corpus["adopted"].as_u64(), Some(2));
    assert_eq!(corpus["files"].as_u64(), Some(2));
    assert!(corpus["approximateBytes"]
        .as_u64()
        .is_some_and(|bytes| bytes > 0));
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn adopted_project_patterns_follow_current_native_module_aliases() {
    let project = TempProject::new("adopted-pattern-alias");
    project.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    project.write(".luaurc", r#"{"aliases":{"game":"./src/first"}}"#);
    for (path, value) in [
        ("src/first/score.tua", 31),
        ("src/second/score.luau", 47),
        ("src/unrelated.tua", 99),
    ] {
        project.write(
            path,
            &format!("local score = if true then 1 else 0\nprint(score, {value})\nprint(score, {value})\nreturn {{ hp = score }}\n"),
        );
    }
    let source = "local model = require(\"@game/score\")\nlocal score = model.hp\nprint(score,";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let config = project.uri_for(".luaurc");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, project.uri()));
    server.send_without_drain(did_open(&uri, source));
    enable_project_pattern_corpus(&mut server.server);
    let work = server
        .server
        .take_next_pattern_corpus_work(Instant::now() + Duration::from_secs(1))
        .expect("adopted sources should be admitted to the opted-in background corpus");
    finish_pattern_work(&mut server.server, work);
    assert_eq!(
        server.server.analysis.project_pattern_corpus_stats().files,
        4
    );
    let inline = json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlineCompletion","params":{
        "textDocument":{"uri":uri}, "position":lsp_position_after(source, "print(score,")
    }});
    let query = |server: &TestServer| {
        server
            .server
            .prepare_standard_inline_completion(&inline)
            .execute(&std::sync::atomic::AtomicBool::new(false))
    };
    let resolve = |server: &mut TestServer, id| {
        server.send_without_drain(
            json!({"jsonrpc":"2.0","id":id,"method":"textDocument/hover","params":{
                "textDocument":{"uri":uri}, "position":lsp_position_after(source, "model.h")
            }}),
        );
        let hover = response_with_id(server.output(), id);
        assert!(
            hover["result"]["contents"]["value"]
                .as_str()
                .is_some_and(|value| value.contains("number")),
            "{hover}"
        );
    };
    resolve(&mut server, 3);
    let first = query(&server);
    server.send_without_drain(cache_stats_request(20));
    let inline_stats = &response_with_id(server.output(), 20)["result"]["inlineCompletion"];
    assert!(
        first[0]["insertText"]
            .as_str()
            .is_some_and(|value| value.trim_start().starts_with("31")),
        "{first}, inline cache stats {inline_stats}"
    );

    server.send_without_drain(did_open(&config, r#"{"aliases":{"game":"./src/second"}}"#));
    let stale = query(&server);
    assert_eq!(stale, json!([]));
    resolve(&mut server, 4);
    let redirected = query(&server);
    assert!(
        redirected[0]["insertText"]
            .as_str()
            .is_some_and(|value| value.trim_start().starts_with("47")),
        "{redirected}"
    );

    let provider = project.uri_for("src/second/score.luau");
    server.send_without_drain(did_open(
        &provider,
        "local score = 1\nprint(score, 53)\nprint(score, 53)\nreturn { hp = score }\n",
    ));
    resolve(&mut server, 5);
    assert_eq!(query(&server), json!([]));
    let changed = server
        .server
        .take_next_pattern_corpus_work(Instant::now() + Duration::from_secs(1))
        .expect("an unsaved adopted provider should refresh its exact line patterns");
    assert_eq!(changed.paths, [project.path.join("src/second/score.luau")]);
    finish_pattern_work(&mut server.server, changed);
    let edited = query(&server);
    assert!(
        edited[0]["insertText"]
            .as_str()
            .is_some_and(|value| value.trim_start().starts_with("53")),
        "{edited}"
    );
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn adopted_statistical_patterns_use_opt_in_background_work() {
    let project = TempProject::new("adopted-statistical-patterns");
    project.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    for (path, local) in [("src/a.tua", "position"), ("src/b.luau", "velocity")] {
        project.write(
            path,
            &format!(
                "local {local} = if true then 0 else 1\n{}",
                format!("{local} = 1\n").repeat(40)
            ),
        );
    }
    let source = "local point = 0\r\npoint =";
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, project.uri()));
    server.send_without_drain(did_open(&uri, source));
    let now = Instant::now() + Duration::from_secs(1);
    assert!(server.server.take_next_pattern_corpus_work(now).is_none());
    server.send_without_drain(did_change_configuration(json!({
        "completion": {"inline": {
            "enabled": true,
            "sources": {"semantic": false, "currentFile": false, "project": false, "statistical": true}
        }}
    })));
    let work = server.server.take_next_pattern_corpus_work(now).unwrap();
    finish_pattern_work(&mut server.server, work);
    let inline = json!({"jsonrpc":"2.0","id":2,"method":"textDocument/inlineCompletion","params":{
        "textDocument":{"uri":uri}, "position":lsp_position_after(source, "\r\npoint =")
    }});
    let result = server
        .server
        .prepare_standard_inline_completion(&inline)
        .execute(&std::sync::atomic::AtomicBool::new(false));
    assert_eq!(result[0]["insertText"], " 1", "{result}");
}

#[test]
#[cfg(not(feature = "luau-migration-spike"))]
fn workspace_warm_batches_files_without_starving_open_file_priority() {
    let temp = TempProject::new("warm-file-batches");
    let main_source = "local main: number = 1\n";

    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", main_source);
    for index in 0..40 {
        temp.write(
            &format!("src/module_{index:02}.tua"),
            &format!("return {{ value = {index} }}\n"),
        );
    }

    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, main_source));

    let first = server
        .server
        .take_next_workspace_warm_work()
        .expect("the first warm batch should exist");
    let WorkspaceWarmWork::Files { files, .. } = first else {
        panic!("files must warm before the snapshot");
    };

    assert_eq!(files.len(), WORKSPACE_WARM_BATCH_SIZE);
    assert_eq!(files[0].0, temp.path.join("src/main.tua"));
    assert_eq!(files[0].1, tua_core::AnalysisWarmPriority::High);

    let second = server
        .server
        .take_next_workspace_warm_work()
        .expect("the remaining warm batch should exist");
    let WorkspaceWarmWork::Files { files, .. } = second else {
        panic!("remaining files must warm before the snapshot");
    };
    assert_eq!(files.len(), 9);
}

#[test]
#[cfg(not(feature = "luau-migration-spike"))]
fn idle_workspace_warm_adopts_files_and_prepares_the_project_snapshot() {
    let temp = TempProject::new("idle-workspace-warm");

    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/main.tua", "local main: number = 1\n");
    temp.write("src/other.lua", "local other = 2\nreturn other\n");

    let mut initialize = initialize_with_root(1, temp.uri());
    initialize["params"]["capabilities"] = json!({
        "workspace": {
            "inlayHint": { "refreshSupport": true },
            "semanticTokens": { "refreshSupport": true }
        }
    });
    let output = run_chunked_messages(vec![
        (Duration::ZERO, vec![initialize]),
        (Duration::from_millis(300), vec![cache_stats_request(100)]),
    ]);
    let warm = &response_with_id(&output, 100)["result"]["workspaceWarm"];

    assert_eq!(warm["discovered"].as_u64(), Some(2));
    assert_eq!(warm["warmed"].as_u64(), Some(2));
    assert_eq!(warm["queuedHigh"].as_u64(), Some(0));
    assert_eq!(warm["queuedLow"].as_u64(), Some(0));
    assert!(warm["snapshotReadyRevision"].is_number());
    assert!(output
        .iter()
        .any(|message| message["method"] == "workspace/inlayHint/refresh"));
    assert!(output
        .iter()
        .any(|message| message["method"] == "workspace/semanticTokens/refresh"));
}

#[test]
#[cfg(not(feature = "luau-migration-spike"))]
fn cache_stats_reports_a_terminal_workspace_snapshot_failure() {
    let mut server = TestServer::new();
    server.server.workspace_warm.enabled = true;
    let revision = server.server.analysis.revision();
    let work = server
        .server
        .take_next_workspace_warm_work()
        .expect("the workspace snapshot should be queued");

    assert!(matches!(
        work,
        WorkspaceWarmWork::Snapshot {
            revision: work_revision
        } if work_revision == revision
    ));
    server.server.finish_workspace_warm(&work, None, false);
    server.send(cache_stats_request(100));

    let warm = &response_with_id(server.output(), 100)["result"]["workspaceWarm"];
    assert_eq!(warm["snapshotReadyRevision"], Value::Null);
    assert_eq!(warm["snapshotFailedRevision"].as_u64(), Some(revision));
}

#[test]
#[cfg(not(feature = "luau-migration-spike"))]
fn edit_rejects_and_requeues_a_stale_workspace_warm_result() {
    let uri = "file:///tmp/stale-workspace-warm.tua";
    let before = "local value = 1\n";
    let after = "local value = 2\n";
    let mut server = TestServer::new();

    server.send_without_drain(did_open(uri, before));
    let work = server
        .server
        .take_next_workspace_warm_work()
        .expect("opened file should be queued");
    let warmed = server.server.analysis.clone();
    let WorkspaceWarmWork::Files { files, .. } = &work else {
        panic!("opened file should warm before the snapshot");
    };
    let (path, priority) = &files[0];

    assert!(warmed.warm_file(path, *priority));
    server.send_without_drain(did_change(uri, after, 2));
    server
        .server
        .finish_workspace_warm(&work, Some(&warmed), true);

    assert_eq!(server.server.workspace_warm.stale_results, 1);
    let retried = server
        .server
        .take_next_workspace_warm_work()
        .expect("stale file should be requeued");
    assert!(matches!(
        retried,
        WorkspaceWarmWork::Files { ref files, .. }
            if files.iter().any(|(_, priority)| *priority == tua_core::AnalysisWarmPriority::High)
    ));
}

#[test]
#[cfg(not(feature = "luau-migration-spike"))]
fn shutdown_abandons_internal_background_jobs() {
    let uri = "file:///tmp/shutdown-workspace-warm.tua";
    let large_uri = "file:///tmp/shutdown-fast-diagnostics.tua";
    let mut server = LspServer::default();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());

    server.handle_message(did_open(uri, "local value = 1\n"));

    assert!(scheduler.dispatch_next_workspace_warm(&mut server));
    assert!(scheduler.has_in_flight());

    scheduler.abandon_internal_background();

    assert!(!scheduler.has_in_flight());

    let large = "-- representative source line\n".repeat(3_000);
    server.handle_message(did_open(large_uri, &large));
    assert!(scheduler.dispatch_due_fast_diagnostic(&mut server, Instant::now()));
    assert!(scheduler.has_in_flight());

    scheduler.abandon_internal_background();

    assert!(!scheduler.has_in_flight());
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn shutdown_abandons_adopted_pattern_corpus_work() {
    let project = TempProject::new("shutdown-adopted-pattern-work");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/main.tua", "return { points = 7 }\n");
    let mut server = LspServer::default();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, SharedReceivedInputState::default());

    server.handle_message(initialize_with_root(1, project.uri()));
    server.handle_message(did_change_configuration(json!({
        "completion": {"inline": {"enabled": true, "sources": {"project": true}}}
    })));
    let now = Instant::now() + Duration::from_secs(1);
    assert!(scheduler.dispatch_due_pattern_corpus(&mut server, now));
    assert!(scheduler.has_in_flight());

    server.handle_message(json!({"jsonrpc":"2.0", "id":2, "method":"shutdown"}));
    scheduler.abandon_internal_background();
    assert!(!scheduler.has_in_flight());
}

#[test]
fn received_document_version_rejects_a_result_before_did_change_is_processed() {
    let uri = "file:///tmp/transport-version-watermark.tua";
    let mut server = LspServer::default();
    let received_input = SharedReceivedInputState::default();
    let (event_tx, event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, std::sync::Arc::clone(&received_input));

    server.handle_message(did_open(uri, "local value = 1\n"));
    received_input
        .document_versions
        .lock()
        .expect("received document version lock")
        .insert(uri.to_owned(), Some(1));
    scheduler.dispatch(
        &mut server,
        slow_background_request(2, Some(uri), 10),
        Some(1),
    );

    received_input
        .document_versions
        .lock()
        .expect("received document version lock")
        .insert(uri.to_owned(), Some(2));
    let result = loop {
        match event_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("worker result")
        {
            ServerEvent::RequestFinished(result) => break result,
            ServerEvent::Input(_)
            | ServerEvent::SpeculativeReady
            | ServerEvent::ShadersFinished(_) => continue,
        }
    };
    let output = scheduler.finish(&mut server, *result);

    assert_eq!(response_with_id(&output, 2)["error"]["code"], -32801);
    assert!(!output
        .iter()
        .any(|message| message["id"] == 2 && message.get("result").is_some()));
}

#[test]
fn did_change_immediately_cancels_stale_foreground_inlay_work() {
    let uri = "file:///tmp/cancel-stale-inlay.tua";
    let mut server = LspServer::default();
    let received_input = SharedReceivedInputState::default();
    let (event_tx, _event_rx) = std::sync::mpsc::sync_channel(EVENT_QUEUE_CAPACITY);
    let mut scheduler = RequestScheduler::new(event_tx, received_input);

    server.handle_message(did_open(uri, "local value = 1\n"));
    scheduler.dispatch(&mut server, inlay_hint_request(2, uri, 0, 0, 1, 0), Some(1));
    server.handle_message(did_change(uri, "local value = 2\n", 2));

    let output = scheduler.cancel_stale_document_requests(
        uri,
        server.document_generations.get(uri).copied(),
        server.document_versions.get(uri).copied(),
    );

    assert_eq!(response_with_id(&output, 2)["error"]["code"], -32801);
}

#[test]
fn reader_preserves_the_document_version_seen_by_each_request() {
    let uri = "file:///tmp/receive-time-version.tua";
    let input = ReceivedInputState::default();
    let old_request = inlay_hint_request(2, uri, 0, 0, 1, 0);
    let new_request = inlay_hint_request(3, uri, 0, 0, 1, 0);

    record_received_input(&did_open(uri, "local value = 1\n"), &input);
    record_received_input(&old_request, &input);
    record_received_input(&did_change(uri, "local value = 2\n", 2), &input);
    record_received_input(&new_request, &input);

    assert_eq!(
        take_received_request_version(
            &json!({ "jsonrpc": "2.0", "id": 2, "result": null }),
            &input,
        ),
        None,
        "a client response in the opposite JSON-RPC direction must not consume the watermark"
    );
    assert_eq!(take_received_request_version(&old_request, &input), Some(1));
    assert_eq!(take_received_request_version(&new_request, &input), Some(2));
}

#[test]
fn did_save_queues_fresh_diagnostics_without_building_on_the_coordinator() {
    let uri = "file:///tmp/save-responsive.tua";
    let other = "file:///tmp/save-unrelated.tua";
    let mut server = TestServer::new();
    server.send_without_drain(did_open(uri, "local value: number = 1\n"));
    server.send_without_drain(did_open(other, "local other = 1\n"));
    server.send_without_drain(json!({
        "jsonrpc": "2.0", "method": "textDocument/didSave",
        "params": {"textDocument": {"uri": uri}, "text": "local value: number = 'wrong'\n"}
    }));
    server.send_without_drain(cache_stats_request(201));
    assert_eq!(
        response_with_id(server.output(), 201)["result"]["parse"]["misses"],
        0
    );
    assert!(server.next_slow_diagnostics_due().unwrap() <= Instant::now());
    server.drain_due_diagnostics(Instant::now());
    assert!(diagnostics_publications(server.output(), uri)
        .iter()
        .any(|message| {
            message["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["code"] == "TL1003")
        }));
}

#[test]
fn save_diagnostics_are_discarded_after_a_newer_edit() {
    let uri = "file:///tmp/save-stale.tua";
    let mut server = LspServer::default();
    server.handle_message(did_open(uri, "local value: number = 1\n"));
    server.handle_message(json!({"jsonrpc":"2.0", "method":"textDocument/didSave", "params":{"textDocument":{"uri":uri}}}));
    let (pending_uri, pending) = server
        .take_next_due_slow_diagnostic(Instant::now())
        .unwrap();
    server.handle_message(did_change(uri, "local value: string = 'fresh'\n", 2));
    assert!(server
        .finish_slow_diagnostics(&pending_uri, pending, vec![json!({"message":"stale"})])
        .is_none());
}
