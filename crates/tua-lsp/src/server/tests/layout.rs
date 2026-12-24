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
local mine = { inspect = function() return true end }
local Layout = mine
assert(Layout.inspect())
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
    server.send(signature_help_request(
        14,
        &uri,
        source,
        "Layout.inspect(hud, ",
    ));
    let signature = response_with_id(server.output(), 14);
    assert_eq!(signature["result"]["activeParameter"], 1, "{signature}");
    assert_signature_label(
        server.output(),
        14,
        "(root: LayoutNode, viewport: LayoutRect) -> LayoutInspection",
    );
    server.send(definition_request(15, &uri, source, "hud:arrange", 1));
    assert_definition_text(server.output(), 15, &uri, source, "hud");
    for (id, needle, owner, member) in [
        (16, "Layout.inspect(hud", "Layout", "inspect"),
        (18, "slots:neighbor", "LayoutGrid", "neighbor"),
        (20, "hud:arrange", "LayoutNode", "arrange"),
        (22, "panel:contains", "LayoutRect", "contains"),
    ] {
        server.send(definition_request(
            id,
            &uri,
            source,
            needle,
            needle.find(member).unwrap() + 1,
        ));
        let location = response_with_id(server.output(), id)["result"].clone();
        let target = format!("tua:/builtins/{owner}.{member}.luau");
        assert_eq!(
            location["uri"],
            target,
            "{:?}",
            response_with_id(server.output(), id)
        );
        server.send(builtin_document_request(id + 1, &target));
        let document = response_with_id(server.output(), id + 1)["result"]
            .as_str()
            .unwrap();
        assert_eq!(range_text(document, &location["range"]), member);
    }
    server.send(definition_request(
        24,
        &uri,
        source,
        "assert(Layout.inspect",
        15,
    ));
    assert_definition_text(server.output(), 24, &uri, source, "inspect");
}

#[test]
fn layout_completion_tracks_replacement_edits() {
    let project = TempProject::new("layout-replacement");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'lua51'\n",
    );
    let source = "return Layout.custom()\n";
    let replacement = "return { custom = function() return 'project' end }\n";
    project.write("src/main.tua", source);
    project.write("src/tualayout.lua", replacement);
    let uri = project.uri_for("src/main.tua");
    let provider = project.uri_for("src/tualayout.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(did_open(&provider, replacement));
    server.send(completion_request(2, &uri, source, "Layout."));
    let labels = completion_labels(server.output(), 2);
    assert!(
        labels.contains(&"custom") && !labels.contains(&"rect"),
        "{labels:?}"
    );

    server.send(did_change(&provider, "return { other = 42 }\n", 2));
    server.send(completion_request(3, &uri, source, "Layout."));
    let labels = completion_labels(server.output(), 3);
    assert!(
        labels.contains(&"other") && !labels.contains(&"custom"),
        "{labels:?}"
    );
}

#[test]
fn layout_options_show_shared_diagnostics_fixes_and_sizing_help() {
    let project = TempProject::new("layout-options");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'lua51'\n",
    );
    let source = "local hud = Layout.box({ widht = 16, height = Layout.fit })\nhud:setConstraints({ width = 125 })\nhud:setWidth(80, 100)\nreturn hud\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "fit"));
    assert_hover_contains(server.output(), 2, "Wrapped height");
    server.send(hover_request(3, &uri, source, "setConstraints"));
    assert_hover_contains(server.output(), 3, "resets height");
    server.send(code_action_request(4, &uri, 0, 25, 0, 30, vec![]));
    server.send(hover_request(5, &uri, source, "setWidth"));
    assert_hover_contains(server.output(), 5, "setWidth(value, minimum?, maximum?)");
    let actions = response_with_id(server.output(), 4);
    assert!(actions.to_string().contains("Use `width`"), "{actions}");
}

#[test]
fn layout_only_suggests_gap_for_groups_that_use_it() {
    let project = TempProject::new("layout-gaps");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\ntarget = 'lua51'\n",
    );
    let source = r#"local a = Layout.row({ spacing = 4 })
local b = Layout.stack({ spacing = 4 })
local c = Layout.arc({ spacing = 4, sweep = 8 })
local d = Layout.fan({ itemWidth = 20, itemHeight = 32, spacing = -1 })
a:setConstraints({ width = 80, minWidth = 100 })
return a, b, c, d
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));
    let report = response_with_id(server.output(), 2).to_string();
    for expected in [
        "sweep exceeds one turn",
        "spacing cannot be negative",
        "fixed width 80 is below minWidth 100",
    ] {
        assert!(report.contains(expected), "{report}");
    }
    for (line, text) in source.lines().take(3).enumerate() {
        let column = text.find("spacing").unwrap();
        let id = 3 + line as u64;
        server.send(code_action_request(
            id,
            &uri,
            line,
            column,
            line,
            column + 7,
            vec![],
        ));
        let actions = response_with_id(server.output(), id).to_string();
        assert_eq!(actions.contains("Use `gap`"), line == 0, "{actions}");
    }
}
