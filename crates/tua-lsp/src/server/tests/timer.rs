use super::*;

#[test]
fn timer_completion_hover_and_callback_diagnostics() {
    let project = TempProject::new("timer-types");
    let source = r#"local group = Timer.new()
local job = group:every(1, function(handle)
  handle:cancel()
end)
group:during(2, function(dt, elapsed, progress, handle)
  local nextProgress: number = progress
  local wrong: string = dt
  handle:cancel()
end)
group:after("bad", function() end)
group:update(0.1)
"#;
    project.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    );
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(completion_request(2, &uri, source, "group:"));
    server.send_without_drain(completion_request(3, &uri, source, "  handle:"));
    server.send_without_drain(json!({
        "jsonrpc":"2.0", "id": 4, "method":"textDocument/hover",
        "params": {"textDocument":{"uri":uri}, "position":lsp_position_after(source,"local jo")}
    }));
    server.send_without_drain(text_document_diagnostic_request(5, &uri));

    for (id, expected) in [
        (
            2,
            &["after", "every", "during", "script", "pause", "clear"][..],
        ),
        (3, &["cancel", "isActive"][..]),
    ] {
        let response = response_with_id(server.output(), id);
        let items = response["result"]["items"].as_array().unwrap();
        for name in expected {
            assert!(
                items.iter().any(|item| item["label"] == *name),
                "{response}"
            );
        }
    }
    let hover = response_with_id(server.output(), 4);
    assert!(
        hover["result"]["contents"]["value"]
            .as_str()
            .is_some_and(|value| value.contains("TimerHandle")),
        "{hover}"
    );
    let diagnostics = document_diagnostic_items(server.output(), 5);
    let lines = diagnostics
        .iter()
        .filter(|item| item["code"] == "TL1100")
        .map(|item| item["range"]["start"]["line"].as_u64().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        lines.into_iter().collect::<Vec<_>>(),
        [6, 9],
        "{diagnostics:?}"
    );
}
