use super::*;

#[test]
fn nested_localization_project_does_not_flag_configured_i18n_as_undefined() {
    let project = TempProject::new("nested-localization-diagnostics");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n[diagnostics]\nundefined_variables = true\n",
    );
    project.write(
        "examples/features/tua.toml",
        "language = 'luau'\nsource = 'src'\n[diagnostics]\nundefined_variables = true\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'locales/en.lua'\n",
    );
    project.write(
        "examples/features/src/locales/en.lua",
        "return { en = { menu = { greeting = 'Hello %{name}' } } }\n",
    );
    let source = "local function greeting(name: string)\n  return I18n.t('menu.greeting', { name = name })\nend\nreturn greeting\n";
    project.write("examples/features/src/localization.tua", source);
    let uri = project.uri_for("examples/features/src/localization.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "I18n."));
    assert!(completion_labels(server.output(), 2).contains(&"t"));
    server.send(completion_request(3, &uri, source, "menu.gr"));
    assert_completion_labels(server.output(), 3, ["menu.greeting"]);
    server.send(hover_request(4, &uri, source, "menu.greeting"));
    assert_hover_contains(server.output(), 4, "Hello %{name}");
    server.send(definition_request(5, &uri, source, "menu.greeting", 2));
    assert_eq!(
        response_with_id(server.output(), 5)["result"]["uri"],
        project.uri_for("examples/features/src/locales/en.lua")
    );
    server.send(references_request(
        6,
        &uri,
        source,
        "menu.greeting",
        2,
        true,
    ));
    assert!(response_with_id(server.output(), 6)["result"]
        .as_array()
        .is_some_and(|references| references.len() >= 2));
    server.send(json!({
        "jsonrpc": "2.0", "id": 7, "method": "tua/localizationCatalog",
        "params": { "uri": uri.clone(), "search": "menu.", "offset": 0 }
    }));
    let catalog_page = &response_with_id(server.output(), 7)["result"];
    assert_eq!(catalog_page["enabled"], true);
    assert_eq!(catalog_page["total"], 1);
    assert_eq!(catalog_page["rows"][0]["key"], "menu.greeting");

    let publications = diagnostics_publications(server.output(), &uri);
    assert!(!publications.is_empty());
    for publication in publications {
        let diagnostics = publication["params"]["diagnostics"].as_array().unwrap();
        assert!(
            !diagnostics.iter().any(|diagnostic| diagnostic["message"]
                .as_str()
                .is_some_and(|message| message.contains("I18n"))),
            "the nested [i18n] config should apply to every diagnostic phase: {diagnostics:#?}"
        );
    }

    let outer_uri = project.uri_for("src/outer.tua");
    let outer_source = "return I18n.t('menu.greeting')\n";
    project.write("src/outer.tua", outer_source);
    server.send(did_open(&outer_uri, outer_source));
    let outer_diagnostics = last_published_diagnostics(server.output(), &outer_uri);
    assert!(
        outer_diagnostics.iter().any(|diagnostic| {
            diagnostic["code"] == "TL2010"
                && diagnostic["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("I18n"))
        }),
        "{outer_diagnostics:#?}"
    );

    project.write(
        "examples/other/tua.toml",
        "language = 'luau'\nsource = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'locales/en.lua'\n",
    );
    project.write(
        "examples/other/src/locales/en.lua",
        "return { en = { menu = { greeting = 'Another project' } } }\n",
    );
    let sibling_uri = project.uri_for("examples/other/src/main.tua");
    let sibling_source = "return I18n.t('menu.greeting')\n";
    project.write("examples/other/src/main.tua", sibling_source);
    server.send(did_open(&sibling_uri, sibling_source));
    server.send(hover_request(
        8,
        &sibling_uri,
        sibling_source,
        "menu.greeting",
    ));
    assert_hover_contains(server.output(), 8, "Another project");
    server.send(references_request(
        9,
        &uri,
        source,
        "menu.greeting",
        2,
        true,
    ));
    assert_eq!(
        response_with_id(server.output(), 9)["result"]
            .as_array()
            .map(Vec::len),
        Some(2),
        "same-named keys in another project must not join this reference set"
    );
}

#[test]
fn localization_editor_requests_follow_catalog_overlay_and_cross_file_wrapper() {
    let project = TempProject::new("localization-editor");
    let config = "language = 'luau'\nsource = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'locales/en.lua'\n";
    let catalog = "return { en = { menu = { play = 'Play %{name}' } } }\n";
    let wrapper = "local function translate(key: I18nKey) return I18n.t(key) end\nreturn { translate = translate }\n";
    let source = "local translate = require('wrapper').translate\nlocal other = translate(\"menu.play\")\nlocal title = I18n.t(\"menu.play\", { name = 'Ada' })\nlocal incomplete = translate(\"menu.pl\")\n";
    project.write("tua.toml", config);
    project.write("src/locales/en.lua", catalog);
    project.write("src/wrapper.tua", wrapper);
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let catalog_uri = project.uri_for("src/locales/en.lua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
        completion_request(2, &uri, source, "translate(\"menu.pl"),
        hover_request(3, &uri, source, "menu.play"),
        definition_request(4, &uri, source, "menu.play", 2),
        references_request(5, &uri, source, "menu.play", 2, true),
        signature_help_request(6, &uri, source, "I18n.t(\"menu.play\", "),
    ]);
    assert_completion_labels(&output, 2, ["menu.play"]);
    assert_hover_contains(&output, 3, "Play %{name}");
    assert_eq!(response_with_id(&output, 4)["result"]["uri"], catalog_uri);
    assert!(response_with_id(&output, 5)["result"]
        .as_array()
        .is_some_and(|items| items.len() >= 3));
    assert!(
        response_with_id(&output, 6)["result"]["signatures"][0]["label"]
            .as_str()
            .is_some_and(|label| {
                label.contains("key: string")
                    && label.contains("args: I18nArgs?")
                    && label.contains("locale: string?")
                    && label.ends_with("-> string")
            })
    );
}

#[test]
fn localization_catalog_request_reports_static_coverage_without_running_lua() {
    let project = TempProject::new("localization-catalog-view");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n[i18n]\nenabled = true\ndefault_locale = 'en'\nfallback_locale = 'en'\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'locales/en.lua'\n[[i18n.catalogs]]\nlocale = 'fr'\npath = 'locales/fr.lua'\n");
    project.write("src/main.tua", "print(I18n.t('menu.play'))\n");
    project.write(
        "src/locales/en.lua",
        "return { en = { menu = { play = 'Play', quit = 'Quit' } } }\n",
    );
    project.write(
        "src/locales/fr.lua",
        "return { fr = { menu = { play = 'Jouer' } } }\n",
    );
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        json!({"jsonrpc":"2.0","id":2,"method":"tua/localizationCatalog","params":{"search":"menu.","offset":0}}),
    ]);
    let result = &response_with_id(&output, 2)["result"];
    assert_eq!(result["enabled"], true);
    assert_eq!(result["total"], 2);
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows[0]["key"], "menu.play");
    assert_eq!(rows[0]["cells"][1]["status"], "translated");
    assert_eq!(rows[1]["key"], "menu.quit");
    assert_eq!(rows[1]["cells"][1]["status"], "fallback");
}

#[test]
fn stock_localization_explorer_uses_the_selected_projects_catalog() {
    let first = TempProject::new("stock-localization-first");
    let second = TempProject::new("stock-localization-second");
    let config = "source = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'en.lua'\n";
    first.write("tua.toml", config);
    second.write("tua.toml", config);
    first.write("src/en.lua", "return { en = { play = 'Play first' } }\n");
    second.write("src/en.lua", "return { en = { play = 'Play second' } }\n");

    let uri = second.uri_for("src/en.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_workspace_folders(
        1,
        [first.uri(), second.uri()],
    ));
    server.send(json!({
        "jsonrpc": "2.0", "id": 2, "method": "tua/localizationCatalog",
        "params": { "uri": uri, "search": "play" }
    }));
    let result = &response_with_id(server.output(), 2)["result"];
    assert_eq!(result["total"], 1);
    assert_eq!(result["rows"][0]["cells"][0]["preview"], "Play second");
    assert_eq!(result["rows"][0]["cells"][0]["uri"], uri);
}

#[test]
fn localization_unknown_key_action_edits_the_fallback_catalog() {
    let project = TempProject::new("localization-key-action");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'locales/en.lua'\n");
    project.write(
        "src/locales/en.lua",
        "return { en = { menu = { play = 'Play' } } }\n",
    );
    let source = "local title = I18n.t('menu.missing')\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let catalog_uri = project.uri_for("src/locales/en.lua");
    let diagnostic = Diagnostic::error(
        project.path.join("src/main.tua"),
        1,
        22,
        "unknown i18n key `menu.missing`",
    )
    .with_code(tua_core::DiagnosticCode::DOMAIN_I18N)
    .with_range(1, 22, 1, 36);
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
        code_action_request(
            2,
            &uri,
            0,
            23,
            0,
            24,
            vec![protocol::lsp_diagnostic_from_core(diagnostic, source)],
        ),
    ]);
    let action = response_with_id(&output, 2)["result"]
        .as_array()
        .unwrap()
        .iter()
        .find(|action| action["title"] == "Add `menu.missing` to fallback catalog")
        .expect("safe missing-key action");
    assert!(action["edit"]["changes"][&catalog_uri][0]["newText"]
        .as_str()
        .unwrap()
        .contains("missing = \"TODO\""));
}

#[test]
fn dialogue_localization_explorer_navigates_sources_and_refreshes_unsaved_prose() {
    let project = TempProject::new("dialogue-localization");
    project.write("tua.toml", "source = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'en.lua'\n");
    project.write("src/en.lua", "return { en = { hello = 'Hello' } }");
    let source = "@dialogue 1\n[start]\n// @id hello\n: Hello (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(json!({"jsonrpc":"2.0","id":2,"method":"tua/localizationCatalog","params":{"uri":uri,"search":"hello"}}));
    let page = &response_with_id(server.output(), 2)["result"];
    assert_eq!(page["rows"][0]["source"]["preview"], "Hello");
    assert_eq!(page["rows"][0]["source"]["uri"], uri);
    server.send(hover_request(3, &uri, source, "hello"));
    assert_hover_contains(server.output(), 3, "dialogue text: hello");
    server.send(definition_request(4, &uri, source, "hello", 2));
    assert!(response_with_id(server.output(), 4)
        .to_string()
        .contains("en.lua"));
    let edited = source.replace(": Hello", ": Changed");
    server.send(did_change(&uri, &edited, 2));
    server.send(json!({"jsonrpc":"2.0","id":5,"method":"tua/localizationCatalog","params":{"uri":uri,"search":"hello"}}));
    assert_eq!(
        response_with_id(server.output(), 5)["result"]["rows"][0]["source"]["preview"],
        "Changed"
    );
    server.send(hover_request(6, &uri, &edited, "hello"));
    assert_hover_contains(server.output(), 6, "dialogue text: hello\nChanged");
}

#[test]
fn dialogue_text_id_rename_has_unquoted_source_edits_and_overlay_conflicts() {
    let project = TempProject::new("dialogue-id-rename");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'en.lua'\n");
    let catalog = "return { en = { shop = { hello = 'Hello', taken = 'Other' } } }";
    project.write("src/en.lua", catalog);
    project.write("src/main.tua", "return I18n.t('shop.hello')");
    let source = "@dialogue 1\n[start]\n// @id shop.hello\n: é🦆 Hello (end)\n";
    project.write("src/scene.tdialogue", source);
    let metadata = json!({"schemaVersion":1,"associations":{"shop.hello":{"en":{"cue":"guide.hello","path":"src/guide.wav"}}},"reviewed":{"shop.hello":{"en":"Hello"}}});
    project.write("dialogue-localization.json", &metadata.to_string());
    project.write("src/other/tua.toml", "language = 'luau'\nsource = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'en.lua'\n");
    project.write("src/other/src/en.lua", catalog);
    let other_source = source.replace(" (end)", "") + "// @id shop.welcome\n: Nested (end)\n";
    project.write("src/other/src/scene.tdialogue", &other_source);
    let uri = project.uri_for("src/scene.tdialogue");
    let other_uri = project.uri_for("src/other/src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let mut other_open = did_open(&other_uri, &other_source);
    other_open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(other_open);
    server.send(prepare_rename_request(2, &uri, source, "shop.hello", 6));
    let prepare_response = response_with_id(server.output(), 2);
    let prepared = &prepare_response["result"];
    assert_eq!(prepared["placeholder"], "hello", "{prepare_response}");
    assert_eq!(prepared["range"]["start"], json!({"line":2,"character":7}));
    assert_eq!(prepared["range"]["end"], json!({"line":2,"character":17}));
    server.send(rename_request(3, &uri, source, "shop.hello", 6, "welcome"));
    let edits = &response_with_id(server.output(), 3)["result"]["changes"];
    assert_eq!(edits.as_object().unwrap().len(), 4);
    assert_eq!(edits[&uri][0]["newText"], "shop.welcome");
    let metadata_uri = project.uri_for("dialogue-localization.json");
    let renamed: Value =
        serde_json::from_str(edits[&metadata_uri][0]["newText"].as_str().unwrap()).unwrap();
    assert_eq!(renamed["reviewed"]["shop.welcome"]["en"], "Hello");
    assert_eq!(
        renamed["associations"]["shop.welcome"]["en"]["cue"],
        "guide.hello"
    );
    assert!(renamed["associations"].get("shop.hello").is_none());
    let mut dirty = metadata.clone();
    dirty["reviewed"]["shop.hello"]["en"] = json!("Unsaved review");
    let mut overlay = rename_request(6, &uri, source, "shop.hello", 6, "welcome");
    overlay["params"]["dialogueMetadata"] =
        json!({"uri":metadata_uri,"version":4,"source":dirty.to_string()});
    server.send(overlay.clone());
    let changes = response_with_id(server.output(), 6)["result"]["documentChanges"]
        .as_array()
        .unwrap();
    let metadata_edit = changes
        .iter()
        .find(|change| change["textDocument"]["uri"] == metadata_uri)
        .unwrap();
    assert_eq!(metadata_edit["textDocument"]["version"], 4);
    let renamed: Value =
        serde_json::from_str(metadata_edit["edits"][0]["newText"].as_str().unwrap()).unwrap();
    assert_eq!(renamed["reviewed"]["shop.welcome"]["en"], "Unsaved review");
    dirty["reviewed"]["shop.welcome"] = json!({"en":"Conflict"});
    overlay["id"] = json!(7);
    overlay["params"]["dialogueMetadata"]["source"] = json!(dirty.to_string());
    server.send(overlay);
    assert!(response_with_id(server.output(), 7)["error"].is_object());
    server.send(references_request(4, &uri, source, "shop.hello", 6, true));
    assert_eq!(
        response_with_id(server.output(), 4)["result"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let catalog_uri = project.uri_for("src/en.lua");
    server.send(did_open(&catalog_uri, catalog));
    server.send(did_change(
        &catalog_uri,
        &catalog.replace("taken", "welcome"),
        2,
    ));
    server.send(rename_request(5, &uri, source, "shop.hello", 6, "welcome"));
    assert!(response_with_id(server.output(), 5)["result"].is_null());
}

#[test]
fn localization_computed_namespaces_are_read_only_in_catalog_and_exports() {
    let project = TempProject::new("computed-catalog");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n[i18n]\nenabled = true\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'en.lua'\n");
    let source = "@dialogue 1\n[start]\n// @id nested.hello\n: Hello\n// @id nested.missing\n: Missing\n// @id safe\n: Safe (end)\n";
    project.write("src/scene.tdialogue", source);
    project.write("src/en.lua", "local key = 'hello'\nreturn { en = { nested = { hello = 'Old', [key] = 'Actual' }, safe = 'Safe' } }\n");
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(
        json!({"jsonrpc":"2.0","id":2,"method":"tua/localizationCatalog","params":{"uri":uri}}),
    );
    let result = response_with_id(server.output(), 2)["result"].clone();
    let rows = result["rows"].as_array().unwrap();
    for key in ["nested.hello", "nested.missing"] {
        let cell = &rows.iter().find(|row| row["key"] == key).unwrap()["cells"][0];
        assert_eq!(cell["editable"], false, "{cell}");
        assert_eq!(cell["status"], "dynamic");
        assert!(cell["exact"].is_null());
    }
    assert_eq!(
        rows.iter().find(|row| row["key"] == "safe").unwrap()["cells"][0]["editable"],
        true
    );
    server.send(json!({"jsonrpc":"2.0","id":3,"method":"tua/localizationEdit","params":{"uri":uri,"changes":[{"key":"nested.hello","locale":"en","expectedSource":"Hello","expected":"Old","value":"New"}]}}));
    assert!(response_with_id(server.output(), 3)["error"].is_object());
    server.send(json!({"jsonrpc":"2.0","id":4,"method":"tua/dialogueProduction","params":{"uri":uri,"locale":"en"}}));
    let production = response_with_id(server.output(), 4)["result"]["production"].clone();
    let row = production["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == "nested.hello")
        .unwrap();
    assert_eq!(row["translations"]["en"]["dynamic"], true);
    assert_eq!(row["translations"]["en"]["editable"], false);
    server.send(json!({"jsonrpc":"2.0","id":5,"method":"tua/localizationEdit","params":{"uri":uri,"changes":[{"key":"safe","locale":"en","expectedSource":"Safe","expected":"Safe","value":"Updated"}]}}));
    assert!(
        response_with_id(server.output(), 5)["result"]["files"][0]["proposedText"]
            .as_str()
            .unwrap()
            .contains("Updated")
    );
}

#[test]
fn dialogue_production_and_translation_proposals_keep_source_and_catalog_conflicts() {
    let project = TempProject::new("dialogue-production");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n[i18n]\nenabled = true\ndefault_locale = 'en'\nfallback_locale = 'en'\n[[i18n.catalogs]]\nlocale = 'en'\npath = 'locales/en.lua'\n[[i18n.catalogs]]\nlocale = 'fr'\npath = 'locales/fr.lua'\n");
    let scene = "@dialogue 1\n@document welcome\n@character Guide \"Guide\"\n[start]\n// @id harbor.hello\nGuide: Hello, %{name}.\n@voice {\"cue\":\"guide.hello\",\"sourceLocale\":\"en\",\"fallback\":\"source\"}\n// @id harbor.next\n-> Continue [target:other#start]\n";
    let other = "@dialogue 1\n@document other\n[start]\n// @id harbor.done\n: Goodbye (end)\n";
    let en = "return { en = { harbor = { hello = 'Old %{name}.', next = 'Continue', done = 'Goodbye' }, dynamic = function() return 'later' end } }\n";
    let fr =
        "return { fr = { -- Keep this comment\n  dynamic = function() return 'calculé' end\n} }\n";
    project.write("src/scene.tdialogue", scene);
    project.write("src/other.tdialogue", other);
    project.write("src/locales/en.lua", en);
    project.write("src/locales/fr.lua", fr);
    let uri = project.uri_for("src/scene.tdialogue");
    let fr_uri = project.uri_for("src/locales/fr.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, scene));
    let page = |id, filter: &str| json!({"jsonrpc":"2.0","id":id,"method":"tua/localizationCatalog","params":{"uri":uri,"filter":filter,"locale":"fr","dialogueOnly":true}});
    server.send(page(2, "missing"));
    let missing = &response_with_id(server.output(), 2)["result"];
    assert_eq!(missing["total"], 3, "{missing}");
    assert_eq!(missing["progress"][1]["translated"], 0);
    server.send(page(3, "changed"));
    assert_eq!(
        response_with_id(server.output(), 3)["result"]["rows"][0]["key"],
        "harbor.hello"
    );
    let request = |id, expected: Value, value: &str| json!({"jsonrpc":"2.0","id":id,"method":"tua/localizationEdit","params":{"uri":uri,"changes":[{"key":"harbor.hello","locale":"fr","expectedSource":"Hello, %{name}.","expected":expected,"value":value}]}});
    server.send(request(4, Value::Null, "Salut, %{name}."));
    let proposal = &response_with_id(server.output(), 4)["result"]["files"][0];
    assert_eq!(proposal["source"], fr, "{proposal}");
    let edited = proposal["proposedText"].as_str().unwrap().to_owned();
    assert!(
        edited.contains("Keep this comment")
            && edited.contains("calculé")
            && edited.contains("Salut, %{name}.")
    );
    let mut open = did_open(&fr_uri, &edited);
    open["params"]["textDocument"]["languageId"] = json!("lua");
    server.send(open);
    server.send(request(5, Value::Null, "Obsolete %{name}."));
    assert!(response_with_id(server.output(), 5)["error"].is_object());
    server.send(request(6, json!("Salut, %{name}."), "Missing placeholder"));
    assert!(response_with_id(server.output(), 6)["error"].is_object());
    server.send(json!({"jsonrpc":"2.0","id":7,"method":"tua/dialogueProduction","params":{"uri":uri,"fileUri":uri,"locale":"fr"}}));
    let production = &response_with_id(server.output(), 7)["result"]["production"];
    assert_eq!(
        production["rows"].as_array().unwrap().len(),
        2,
        "{production}"
    );
    assert_eq!(production["rows"][0]["voice"]["cue"], "guide.hello");
    assert_eq!(
        production["rows"][0]["translations"]["fr"]["exact"],
        "Salut, %{name}."
    );
    assert_eq!(production["nodes"].as_array().unwrap().len(), 2);
    assert_eq!(production["nodes"][1]["external"], true);
    assert_eq!(production["edges"][0]["to"], "other.tdialogue#start");
    server.send(json!({"jsonrpc":"2.0","id":8,"method":"tua/localizationCatalog","params":{"uri":uri,"filter":"changed","locale":"fr","reviewed":{"harbor.done":{"fr":"Old goodbye"}}}}));
    let reviewed = &response_with_id(server.output(), 8)["result"]["rows"];
    assert!(reviewed
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["key"] == "harbor.done"));
}
