use super::*;

#[test]
fn scope_completion_hover_and_cleanup_diagnostics() {
    let project = TempProject::new("scope-types");
    let source = r#"local scope = Scope.new()
scope:defer(function()
  print("closed")
end)
local child = scope:child()
child:defer(42)
scope:close()
local function hold(owner: Scope) end
Screens.new():switch({
  enter = function(visit: ScreenVisit)
    hold(visit:child())
    hold(visit)
  end,
})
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
    server.send_without_drain(completion_request(2, &uri, source, "scope:"));
    server.send_without_drain(json!({
        "jsonrpc": "2.0", "id": 3, "method": "textDocument/hover",
        "params": {"textDocument":{"uri":uri}, "position":lsp_position_after(source, "local chi")}
    }));
    server.send_without_drain(text_document_diagnostic_request(4, &uri));

    let response = response_with_id(server.output(), 2);
    let items = response["result"]["items"].as_array().unwrap();
    for name in ["defer", "child", "close", "isClosed"] {
        assert!(items.iter().any(|item| item["label"] == name), "{response}");
    }
    let hover = response_with_id(server.output(), 3);
    assert!(
        hover["result"]["contents"]["value"]
            .as_str()
            .is_some_and(|value| value.contains("Scope")),
        "{hover}"
    );
    let diagnostics = document_diagnostic_items(server.output(), 4);
    let lines = diagnostics
        .iter()
        .filter(|item| item["code"] == "TL1100")
        .map(|item| item["range"]["start"]["line"].as_u64().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        lines.into_iter().collect::<Vec<_>>(),
        [5, 11],
        "{diagnostics:?}"
    );
}
