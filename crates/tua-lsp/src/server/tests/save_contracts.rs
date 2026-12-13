use super::*;

#[test]
fn imported_save_contract_keeps_snapshot_completion_and_hover() {
    let project = TempProject::new("save-contract-editor");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let profile = "return Save.contract({slot = 'profile', version = 1, schema = Save.record({score = Save.number(0), name = Save.string('Ada')})})\n";
    project.write("src/profile.tua", profile);
    let source = "local Profile = require('profile')\nlocal initial = Profile:defaults()\nprint(initial.s)\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let profile_uri = project.uri_for("src/profile.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(did_open(&profile_uri, profile));
    server.send(completion_request(2, &uri, source, "initial.s"));
    server.send(hover_request(3, &uri, source, "nitial ="));
    server.send(signature_help_request(4, &uri, source, "Profile:defaults("));
    server.send(hover_request(5, &uri, source, "efaults()"));
    server.send(hover_request(6, &profile_uri, profile, "ontract({"));
    let output = server.output();
    assert_completion_labels(output, 2, ["name", "score"]);
    let items = response_with_id(output, 2)["result"]["items"]
        .as_array()
        .unwrap();
    assert_eq!(items[0]["detail"], "string");
    assert_eq!(items[1]["detail"], "number");
    assert_hover_contains(output, 3, "score");
    assert!(
        response_with_id(output, 4)["result"]["signatures"][0]["label"]
            .as_str()
            .is_some_and(|label| label.contains("score: number") && label.contains("name: string"))
    );
    assert!(
        response_with_id(output, 4)["result"]["signatures"][0]["documentation"]["value"]
            .as_str()
            .is_some_and(|doc| doc.contains("deep-copied"))
    );
    assert_hover_contains(output, 5, "deep-copied");
    assert_hover_contains(output, 6, "versioned save slot");
    assert_hover_contains(output, 6, "score: number");
    server.send(did_change(
        &profile_uri,
        &profile.replace("score", "stamina"),
        2,
    ));
    server.send(completion_request(7, &uri, source, "initial.s"));
    assert_completion_labels(server.output(), 7, ["name", "stamina"]);
}

#[test]
fn loaded_save_snapshot_coalesced_into_store_keeps_members_after_edit() {
    let project = TempProject::new("save-store-coalesce");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let profile = "return Save.contract({slot = 'profile', version = 1, schema = Save.record({stars = Save.number(0)})})\n";
    project.write("src/profile.tua", profile);
    let source = "local Profile = require('profile')\nlocal saved = Profile:load()\nlocal game = store({profile = saved or Profile:defaults()})\nlocal state = game:get()\nprint(state.profile.s)\n";
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let profile_uri = project.uri_for("src/profile.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(did_open(&profile_uri, profile));
    server.send(completion_request(2, &uri, source, "state.profile.s"));
    server.send(hover_request(3, &uri, source, "state.profile"));
    assert_completion_labels(server.output(), 2, ["stars"]);
    assert_hover_contains(server.output(), 3, "stars");

    server.send(did_change(
        &profile_uri,
        &profile.replace("stars", "stamina"),
        2,
    ));
    server.send(completion_request(4, &uri, source, "state.profile.s"));
    assert_completion_labels(server.output(), 4, ["stamina"]);
}

#[test]
fn historical_schema_contract_signature_and_typed_callback_fields() {
    let project = TempProject::new("historical-save-schema");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = r#"local profile = Save.contract({
  slot = "profile",
  version = 2,
  schema = Save.record({ score = Save.number(0) }),
  migration_schemas = { [1] = Save.record({ points = Save.number(0) }) },
  migrations = {
    [1] = function(old)
      return { score = old.points }
    end,
  },
})
return profile
"#;
    let uri = project.uri_for("src/main.tua");
    project.write("src/main.tua", source);
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "old."));
    server.send(hover_request(3, &uri, source, "old.points"));
    server.send(signature_help_request(4, &uri, source, "Save.contract("));
    assert_completion_labels(server.output(), 2, ["points"]);
    assert_hover_contains(server.output(), 3, "number");
    let signature = &response_with_id(server.output(), 4)["result"]["signatures"][0];
    assert!(
        signature["label"].as_str().is_some_and(|label| {
            label.contains("SaveContract") && label.contains("score: number")
        }),
        "{signature}"
    );
    assert!(
        signature["documentation"]["value"]
            .as_str()
            .is_some_and(|doc| { doc.contains("migration_schemas") }),
        "{signature}"
    );
}
