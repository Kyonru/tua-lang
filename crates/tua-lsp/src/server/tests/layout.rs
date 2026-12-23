use super::*;

#[test]
fn layout_rectangles_complete_through_chained_calls() {
    let project = TempProject::new("layout-rectangles");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'lua51'\n",
    );
    let source = r#"local panel = Layout.rect(0, 0, 800, 480):inset(24):align(320, 180)
local coin = Layout.box({ width = Layout.fit })
coin:setContentSize(20, 8)
local hud = Layout.stack({ children = { coin } })
hud:arrange(panel)
local report = Layout.inspect(hud, panel)
local available = report.entries[1].width.available
local slots = Layout.grid({ count = 20, cellWidth = 20, cellHeight = 20 })
slots:arrange(panel)
local nextSlot = slots:neighbor(1, "right")
local hand = Layout.fan({ count = 3, itemWidth = 20, itemHeight = 40 })
hand:setFocus(1)
local wheel = Layout.arc({ count = 4 })
wheel:arrange(panel)
local x, y = wheel:pose(2)
return panel:contains(10, 10)
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "Layout."));
    let module = completion_labels(server.output(), 2);
    for item in [
        "inspect",
        "pick",
        "toLocal",
        "neighbor",
        "rect",
        "row",
        "column",
        "stack",
        "wrap",
        "grid",
        "arc",
        "fan",
        "box",
        "fit",
        "fill",
        "measureText",
    ] {
        assert!(module.contains(&item), "{module:?}");
    }
    server.send(completion_request(3, &uri, source, "panel:"));
    let labels = completion_labels(server.output(), 3);
    for method in [
        "align",
        "center",
        "contains",
        "inset",
        "split",
        "unpack",
        "scrollLimit",
        "reveal",
    ] {
        assert!(labels.contains(&method), "{labels:?}");
    }
    server.send(hover_request(4, &uri, source, "contains"));
    assert_hover_contains(server.output(), 4, "boolean");
    server.send(completion_request(5, &uri, source, "coin:"));
    let leaf = completion_labels(server.output(), 5);
    assert!(
        leaf.contains(&"setContentSize") && !leaf.contains(&"insert"),
        "{leaf:?}"
    );
    server.send(completion_request(6, &uri, source, "hud:"));
    let group = completion_labels(server.output(), 6);
    for method in [
        "insert",
        "remove",
        "setVisible",
        "arrange",
        "invalidate",
        "setConstraints",
    ] {
        assert!(group.contains(&method), "{group:?}");
    }
    assert!(!group.contains(&"setContentSize"));
    server.send(completion_request(7, &uri, source, "slots:"));
    let grid = completion_labels(server.output(), 7);
    for method in [
        "cell",
        "indexAt",
        "neighbor",
        "visibleRange",
        "reveal",
        "scrollLimit",
        "setCount",
    ] {
        assert!(grid.contains(&method), "{grid:?}");
    }
    server.send(completion_request(8, &uri, source, "hand:"));
    let hand = completion_labels(server.output(), 8);
    assert!(hand.contains(&"setFocus") && hand.contains(&"pose"));
    server.send(completion_request(9, &uri, source, "wheel:"));
    let wheel = completion_labels(server.output(), 9);
    assert!(wheel.contains(&"pose") && !wheel.contains(&"setFocus"));
    server.send(hover_request(10, &uri, source, "pose"));
    assert_hover_contains(server.output(), 10, "number");
    server.send(hover_request(11, &uri, source, "neighbor"));
    assert_hover_contains(server.output(), 11, "number");
    server.send(completion_request(12, &uri, source, "report."));
    let report = completion_labels(server.output(), 12);
    for field in ["fits", "stats", "entries"] {
        assert!(report.contains(&field), "{report:?}");
    }
    server.send(hover_request(13, &uri, source, "available"));
    assert_hover_contains(server.output(), 13, "number");
}
