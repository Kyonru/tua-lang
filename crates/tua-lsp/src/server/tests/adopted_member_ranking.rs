use super::*;

const CONFIG: &str =
    "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"luajit\"\n";

fn labels(output: &[Value], id: u64) -> Vec<String> {
    let reply = response_with_id(output, id);
    let items = reply["result"]["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(reply["result"]["usageRankingLimited"], false);
    // The protocol array and client sortText must describe the same ranking.
    assert!(items.windows(2).all(|items| {
        items[0]["sortText"].as_str().unwrap() <= items[1]["sortText"].as_str().unwrap()
    }));
    items
        .iter()
        .map(|item| item["label"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn adopted_luau_member_usage_ranking_tracks_native_overlay_sites_without_guessed_names() {
    let project = TempProject::new("adopted-native-member-usage");
    project.write("tua.toml", CONFIG);
    let source = r#"local rankedPlayer = {name = "Ada", pos = {x = 0}, stats = {hp = 7}}
local observed = rankedPlayer.stats.hp
-- rankedPlayer.name rankedPlayer.name rankedPlayer.name
local text = "rankedPlayer.name rankedPlayer.name rankedPlayer.name"
local result = rankedPlayer.
"#;
    let other = r#"local other = {pos = {x = 0}, name = "Scout"}
return other.pos.x + other.pos.x
"#;
    let changed = r#"local other = {pos = {x = 0}, name = "Scout"}
return other.name .. other.name .. other.name
"#;
    project.write("src/main.tua", source);
    project.write("src/other.luau", other);
    let main = project.uri_for("src/main.tua");
    let dependency = project.uri_for("src/other.luau");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, project.uri()));
    server.send_without_drain(did_open(&main, source));
    server.send_without_drain(completion_request(
        2,
        &main,
        source,
        "local result = rankedPlayer.",
    ));
    assert_eq!(labels(server.output(), 2), ["stats", "pos", "name"]);
    server.send_without_drain(did_open(&dependency, changed));
    server.send_without_drain(completion_request(
        3,
        &main,
        source,
        "local result = rankedPlayer.",
    ));
    assert_eq!(labels(server.output(), 3), ["stats", "name", "pos"]);
    server.send_without_drain(did_close(&dependency));
    server.send_without_drain(completion_request(
        4,
        &main,
        source,
        "local result = rankedPlayer.",
    ));
    assert_eq!(labels(server.output(), 4), ["stats", "pos", "name"]);
}

#[test]
fn adopted_luau_member_usage_cannot_outrank_actual_upstream_type_correctness() {
    let project = TempProject::new("adopted-member-expected-type-rank");
    project.write("tua.toml", CONFIG);
    let source = r#"local player = {hp = 7, name = "Ada"}
local repeated = player.name .. player.name .. player.name
local expected: number = player.
"#;
    project.write("src/main.tua", source);
    let main = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&main, source),
        completion_request(2, &main, source, "local expected: number = player."),
    ]);
    assert_eq!(labels(&output, 2), ["hp", "name"]);
}

#[test]
fn adopted_luau_member_usage_ranks_prior_calls_without_current_token_proximity_bonus() {
    let project = TempProject::new("adopted-member-current-token-rank");
    project.write("tua.toml", CONFIG);
    let source = r#"local Player = {
    makePlayer = function(name: string) return {name = name} end,
    move = function(player: {name: string}) return player end,
}
local player = Player.makePlayer("Ada")
Player.move(player)
"#;
    project.write("src/main.tua", source);
    let main = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&main, source),
        completion_request(2, &main, source, "\nPlayer."),
    ]);
    // Query the second call's exact member token. Its own proximity is
    // neutral, so the actual prior equally frequent use ranks first.
    assert_eq!(labels(&output, 2), ["makePlayer", "move"]);
}

#[test]
fn adopted_luau_native_health_reports_actual_retained_varied_cursor_and_edit() {
    let project = TempProject::new("adopted-native-prepared-health");
    project.write("tua.toml", CONFIG);
    let source = r#"local player = {hp = 7, name = "Ada"}
local observed = player.hp
local label = player.name
return observed
"#;
    project.write("src/main.tua", source);
    let main = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_root(1, project.uri()));
    server.send_without_drain(did_open(&main, source));
    server.send_without_drain(hover_request(2, &main, source, "player.hp"));
    server.send_without_drain(completion_request(
        3,
        &main,
        source,
        "local label = player.",
    ));
    server.send_without_drain(
        json!({"jsonrpc":"2.0","id":4,"method":"tua/cacheStats","params":null}),
    );
    assert!(labels(server.output(), 3).contains(&"name".into()));
    let reply = response_with_id(server.output(), 4);
    let native = &reply["result"]["nativeLuau"];
    let sessions = native["sessions"]
        .as_object()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(sessions.len(), 1);
    let session = sessions.values().next().unwrap();
    assert_eq!(session["revision"], native["revision"]);
    assert_eq!(session["status"], "checked");
    assert_eq!(
        session["metrics"]["preparedSnapshotReused"], true,
        "{session}"
    );
    assert_eq!(session["metrics"]["hostInputsReused"], true, "{session}");
    assert_eq!(session["metrics"]["checkedModules"], json!([]));
    assert_eq!(session["metrics"]["validatedModules"], 0);
    assert!(session["metrics"]["retainedModules"].as_u64().unwrap() > 0);
    let old_revision = native["revision"].as_u64().unwrap();

    let edited = source.replace("name", "score");
    server.send_without_drain(did_change(&main, &edited, 2));
    server.send_without_drain(completion_request(
        5,
        &main,
        &edited,
        "local label = player.",
    ));
    server.send_without_drain(
        json!({"jsonrpc":"2.0","id":6,"method":"tua/cacheStats","params":null}),
    );
    let mut changed_labels = labels(server.output(), 5);
    changed_labels.sort();
    assert_eq!(changed_labels, ["hp", "score"]);
    let reply = response_with_id(server.output(), 6);
    let native = &reply["result"]["nativeLuau"];
    assert!(native["revision"].as_u64().unwrap() > old_revision);
    let session = native["sessions"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap();
    assert_eq!(session["revision"], native["revision"]);
    // A background diagnostic may have already prepared this exact new
    // revision. The semantic proof is the new field and revision, not a
    // requirement that an interactive request redundantly validate it.
    assert_eq!(session["status"], "checked");
}
