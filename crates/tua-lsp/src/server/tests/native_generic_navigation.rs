use super::*;

#[test]
fn a_type_alias_applied_to_a_generic_keeps_its_own_identity() {
    let uri = test_file_uri!("applied-generic-alias.luau");
    let source = r#"type Identity<Value> = Value

local function keep<T>(value: Identity<T>): T
  return value
end

return keep
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "Identity<T>", 1),
        references_request(3, uri, source, "Identity<T>", 1, true),
        rename_request(4, uri, source, "Identity<T>", 1, "Preserved"),
        definition_request(5, uri, source, "Identity<T>", "Identity<".len()),
    ]);
    assert_definition_text(&output, 2, uri, source, "Identity");
    assert_reference_texts(&output, 3, source, ["Identity", "Identity"]);
    assert_rename_edit_texts(
        &output,
        4,
        uri,
        source,
        ["Identity", "Identity"],
        "Preserved",
    );
    assert_definition_text(&output, 5, uri, source, "T");
    assert_eq!(
        response_with_id(&output, 5)["result"]["range"]["start"]["line"],
        2
    );
}

#[test]
fn checked_generic_bindings_drive_navigation_and_rename_in_both_suffixes() {
    let source = r#"type Item = number

local function outer<Item>(value: Item): Item
  local function inner<Item>(value: Item): Item
    return value
  end

  local copy: Item = value
  return copy
end

type Callable<Items...> = (Items...) -> Items...

local function echo<Args...>(...: Args...): Args...
  return ...
end

return { outer = outer, echo = echo }
"#;
    for suffix in ["tua", "luau"] {
        let project = TempProject::new(&format!("checked-generic-{suffix}"));
        project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
        let path = format!("src/binders.{suffix}");
        project.write(&path, source);
        let uri = project.uri_for(&path);
        let mut server = TestServer::new();
        server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
        server.send(did_open(&uri, source));
        server.send(definition_request(
            2,
            &uri,
            source,
            "copy: Item",
            "copy: ".len(),
        ));
        server.send(definition_request(
            3,
            &uri,
            source,
            "inner<Item>(value: Item",
            "inner<Item>(value: ".len(),
        ));
        server.send(references_request(
            4,
            &uri,
            source,
            "copy: Item",
            "copy: ".len(),
            true,
        ));
        server.send(rename_request(
            5,
            &uri,
            source,
            "copy: Item",
            "copy: ".len(),
            "OuterValue",
        ));
        server.send(definition_request(
            6,
            &uri,
            source,
            "...: Args...",
            "...: ".len(),
        ));
        server.send(references_request(7, &uri, source, "(Items...)", 1, true));
        server.send(rename_request(
            8,
            &uri,
            source,
            "...: Args...",
            "...: ".len(),
            "Arguments",
        ));
        server.send(document_highlight_request(
            9,
            &uri,
            source,
            "...: Args...",
            "...: ".len(),
        ));

        let output = server.output();
        assert_definition_text(output, 2, &uri, source, "Item");
        assert_definition_text(output, 3, &uri, source, "Item");
        assert_eq!(
            response_with_id(output, 2)["result"]["range"]["start"]["line"],
            2
        );
        assert_eq!(
            response_with_id(output, 3)["result"]["range"]["start"]["line"],
            3
        );
        assert_reference_texts(output, 4, source, ["Item", "Item", "Item", "Item"]);
        assert_rename_edit_texts(
            output,
            5,
            &uri,
            source,
            ["Item", "Item", "Item", "Item"],
            "OuterValue",
        );
        let edits = response_with_id(output, 5)["result"]["changes"][&uri]
            .as_array()
            .unwrap();
        let lines = edits
            .iter()
            .map(|edit| edit["range"]["start"]["line"].as_u64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(lines, [2, 2, 2, 7]);

        assert_definition_text(output, 6, &uri, source, "Args");
        assert_reference_texts(output, 7, source, ["Items", "Items", "Items"]);
        assert_rename_edit_texts(
            output,
            8,
            &uri,
            source,
            ["Args", "Args", "Args"],
            "Arguments",
        );
        assert_document_highlight_texts(output, 9, source, ["Args", "Args", "Args"]);
    }
}
