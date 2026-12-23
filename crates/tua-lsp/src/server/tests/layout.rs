use super::*;

#[test]
fn layout_rectangles_complete_through_chained_calls() {
    let project = TempProject::new("layout-rectangles");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'lua51'\n",
    );
    let source = "local panel = Layout.rect(0, 0, 800, 480):inset(24):align(320, 180)\nreturn panel:contains(10, 10)\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "Layout."));
    assert!(completion_labels(server.output(), 2).contains(&"rect"));
    server.send(completion_request(3, &uri, source, "panel:"));
    let labels = completion_labels(server.output(), 3);
    for method in ["align", "center", "contains", "inset", "split", "unpack"] {
        assert!(labels.contains(&method), "{labels:?}");
    }
    server.send(hover_request(4, &uri, source, "contains"));
    assert_hover_contains(server.output(), 4, "boolean");
}
