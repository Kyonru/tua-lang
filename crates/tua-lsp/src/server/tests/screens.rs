use super::*;

#[test]
fn screens_completion_hover_and_entry_argument_diagnostics() {
    let project = TempProject::new("screens-types");
    let source = r#"local stack = Screens.new()
local game: Screen<string, number> = {
  enter = function(visit: ScreenVisit, level: string, count: number)
    visit:defer(function() print(level, count) end)
  end,
}
stack:switch(game, "harbor", 2)
stack:push(game, "harbor", "wrong")
stack:switch(game, "harbor", "wrong")
stack:switch(game, "harbor")
stack:reset(game, "harbor", 3)
stack:reset(game, "harbor", "wrong")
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
    server.send_without_drain(completion_request(2, &uri, source, "stack:"));
    server.send_without_drain(completion_request(3, &uri, source, "    visit:"));
    server.send_without_drain(json!({
        "jsonrpc": "2.0", "id": 4, "method": "textDocument/hover",
        "params": {"textDocument":{"uri":uri}, "position":lsp_position_after(source, "stack:swi")}
    }));
    server.send_without_drain(text_document_diagnostic_request(5, &uri));

    for (id, expected) in [
        (2, &["switch", "reset", "push", "pop", "close"][..]),
        (3, &["defer", "child", "isClosed"][..]),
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
            .is_some_and(|value| value.contains("ScreenStack")),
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
        [7, 8, 9, 11],
        "{diagnostics:?}"
    );
}
