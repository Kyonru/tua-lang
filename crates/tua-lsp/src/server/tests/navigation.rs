use super::*;

fn standalone_navigation_uri(name: &str) -> String {
    format!("{}{name}.luau", test_file_uri!(""))
}
use std::fmt::Write as _;

#[test]
fn retained_import_navigation_uses_current_authored_ranges() {
    let project = TempProject::new("retained-import-navigation");
    let provider = "export type Actor = { hit: number }\nreturn { hit = 4 }\n";
    let incomplete =
        "-- A comment changes the old field position.\nexport type Actor = { hit: string\n";
    let source = r#"local library = require("./provider")
local actor: library.Actor = library
local strength = actor.hit
return strength
"#;
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/provider.luau", provider);
    project.write("src/main.tua", source);
    let consumer_uri = project.uri_for("src/main.tua");
    let provider_uri = project.uri_for("src/provider.luau");
    let property = |id| definition_request(id, &consumer_uri, source, "actor.hit", "actor.".len());
    let mut server = TestServer::new();
    for message in [
        initialize_with_pull_diagnostics(1, project.uri(), true),
        did_open(&provider_uri, provider),
        did_open(&consumer_uri, source),
        property(2),
        did_change(&provider_uri, incomplete, 2),
        hover_request(3, &consumer_uri, source, "hit"),
        property(4),
        definition_request(5, &consumer_uri, source, "library.Actor", "library.".len()),
        did_close(&provider_uri),
        property(6),
    ] {
        server.send(message);
    }
    let output = server.output();

    assert_definition_text(output, 2, &provider_uri, provider, "hit");
    assert_hover_contains(output, 3, "hit: number");
    let omitted = response_with_id(output, 4);
    assert_eq!(omitted["error"]["code"], -32803, "{omitted:#?}");
    assert_definition_text(output, 5, &provider_uri, incomplete, "Actor");
    assert_definition_text(output, 6, &provider_uri, provider, "hit");
}

#[test]
fn structural_annotations_reach_local_and_imported_declarations() {
    let temp = TempProject::new("structural-annotation-definition");
    let contracts = "export type Updatable = { update: () -> () }\nreturn {}\n";
    let source = r#"local contracts = require("./contracts")
type Drawable = { draw: () -> () }

local actor: contracts.Updatable & Drawable = {
  update = function() end,
  draw = function() end,
}
return actor
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/contracts.luau", contracts);
    let main_uri = temp.uri_for("src/main.tua");
    let contracts_uri = temp.uri_for("src/contracts.luau");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&main_uri, source),
        did_open(&contracts_uri, contracts),
        definition_request(
            2,
            &main_uri,
            source,
            "contracts.Updatable",
            "contracts.".len(),
        ),
        definition_request(3, &main_uri, source, "& Drawable", 2),
    ]);
    assert_definition_text(&output, 2, &contracts_uri, contracts, "Updatable");
    assert_definition_text(&output, 3, &main_uri, source, "Drawable");
}

#[test]
fn store_state_field_definition_tracks_unsaved_initializer_edit() {
    let temp = TempProject::new("store-state-field-definition");
    let source = "local game = store({ score = 0 })\nlocal state = game:get()\nreturn { score = state.score }\n";
    let edited = source
        .replace("score = 0", "health = 0")
        .replace("state.score", "state.health");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let initial_output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        definition_request(2, &uri, source, "state.score", "state.".len()),
    ]);
    assert_definition_text(&initial_output, 2, &uri, source, "score");
    let edited_output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        did_change(&uri, &edited, 2),
        definition_request(3, &uri, &edited, "state.health", "state.".len()),
    ]);
    assert_definition_text(&edited_output, 3, &uri, &edited, "health");
}

#[test]
fn outer_local_definition_survives_nested_shadow_and_unsaved_edit() {
    let uri = &standalone_navigation_uri("shadowed-outer-local-definition");
    let source = r#"local value = { outer = 1 }
local function use_inner()
  local value = { inner = "ok" }
  local inside = value.inner
  return inside
end
local outside = value.outer
"#;
    let edited = source.replace("outer = 1", "outer = 2");
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "value.inner", 0),
        definition_request(3, uri, source, "value.outer", 0),
        hover_request(4, uri, source, "outside ="),
        references_request(6, uri, source, "value.outer", 0, true),
        rename_request(7, uri, source, "value.outer", 0, "renamed"),
    ]);
    assert_eq!(
        response_with_id(&output, 2)["result"]["range"]["start"]["line"],
        2
    );
    assert_eq!(
        response_with_id(&output, 3)["result"]["range"]["start"]["line"],
        0,
        "outer use should navigate to the outer declaration"
    );
    assert_hover_contains(&output, 4, "outside: number");
    let references = response_with_id(&output, 6)["result"]
        .as_array()
        .expect("outer local references should be returned");
    let mut lines = references
        .iter()
        .map(|reference| reference["range"]["start"]["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [0, 6], "outer references must exclude inner shadow");
    let edits = response_with_id(&output, 7)["result"]["changes"][uri]
        .as_array()
        .expect("outer local rename edits should be returned");
    let mut edit_lines = edits
        .iter()
        .map(|edit| edit["range"]["start"]["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    edit_lines.sort_unstable();
    assert_eq!(edit_lines, [0, 6], "outer rename must exclude inner shadow");
    let edited_output = run_messages(vec![
        did_open(uri, source),
        did_change(uri, &edited, 2),
        definition_request(5, uri, &edited, "value.outer", 0),
    ]);
    assert_eq!(
        response_with_id(&edited_output, 5)["result"]["range"]["start"]["line"],
        0,
        "outer definition should recover after unsaved edit"
    );
}

#[test]
fn anonymous_callback_parameter_definition_and_rename_use_scope_binding() {
    let uri = &standalone_navigation_uri("anonymous-callback-navigation");
    let source = r#"type Box<T> = { value: T }
local function box<T>(value: T): Box<T> return { value = value } end
local function map(value: number, callback: (n: number) -> number): number return callback(value) end
local result = map(box(3).value, function(n) return n + 1 end)
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "return n + 1", "return ".len()),
        prepare_rename_request(3, uri, source, "return n + 1", "return ".len()),
        references_request(4, uri, source, "return n + 1", "return ".len(), true),
        rename_request(5, uri, source, "return n + 1", "return ".len(), "item"),
    ]);
    let definition = &response_with_id(&output, 2)["result"]["range"];
    assert_eq!(definition["start"]["line"], 3);
    assert_eq!(definition["start"]["character"], 42);
    assert_eq!(response_with_id(&output, 3)["result"]["placeholder"], "n");
    assert_eq!(
        response_with_id(&output, 3)["result"]["range"]["start"]["character"],
        52
    );
    let references = response_with_id(&output, 4)["result"]
        .as_array()
        .expect("callback references should be returned");
    assert_eq!(references.len(), 2);
    let edits = response_with_id(&output, 5)["result"]["changes"][uri]
        .as_array()
        .expect("callback rename edits should be returned");
    assert_eq!(edits.len(), 2);
    let mut edit_columns = edits
        .iter()
        .map(|edit| edit["range"]["start"]["character"].as_u64().unwrap())
        .collect::<Vec<_>>();
    edit_columns.sort_unstable();
    assert_eq!(edit_columns, [42, 52]);
}

#[test]
fn inner_only_local_does_not_navigate_or_rename_from_outer_scope() {
    let uri = test_file_uri!("inner-only-local-navigation.tua");
    let source = "local function inner()\n  local ghost = 3\n  return ghost\nend\nprint(ghost)\n";
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "print(ghost)", "print(".len()),
        prepare_rename_request(3, uri, source, "print(ghost)", "print(".len()),
        rename_request(4, uri, source, "print(ghost)", "print(".len(), "renamed"),
    ]);
    assert!(response_with_id(&output, 2)["result"].is_null());
    assert!(response_with_id(&output, 3)["result"].is_null());
    assert!(response_with_id(&output, 4)["result"].is_null());
}

#[test]
fn nested_anonymous_callback_parameters_rename_independently() {
    let uri = &standalone_navigation_uri("nested-anonymous-callbacks");
    let source = r#"local outer = function(n)
  local inner = function(n)
    return n + 2
  end
  return n + inner(1)
end
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "return n + inner", "return ".len()),
        definition_request(3, uri, source, "return n + 2", "return ".len()),
        rename_request(
            4,
            uri,
            source,
            "return n + inner",
            "return ".len(),
            "outerParam",
        ),
        rename_request(
            5,
            uri,
            source,
            "return n + 2",
            "return ".len(),
            "innerParam",
        ),
    ]);
    assert_eq!(
        response_with_id(&output, 2)["result"]["range"]["start"]["line"],
        0
    );
    assert_eq!(
        response_with_id(&output, 3)["result"]["range"]["start"]["line"],
        1
    );
    for (id, expected_lines) in [(4, [0, 4]), (5, [1, 2])] {
        let edits = response_with_id(&output, id)["result"]["changes"][uri]
            .as_array()
            .expect("nested callback rename edits should be returned");
        let mut lines = edits
            .iter()
            .map(|edit| edit["range"]["start"]["line"].as_u64().unwrap())
            .collect::<Vec<_>>();
        lines.sort_unstable();
        assert_eq!(lines, expected_lines);
    }
}

#[test]
fn definition_resolves_metatable_method_and_self_field() {
    let uri = &standalone_navigation_uri("metatable-definition");
    let source = r#"local Account = {}
Account.__index = Account

local function newAccount(name: string, balance: number)
  return setmetatable({ name = name, balance = balance }, Account)
end

type Account = typeof(newAccount("", 0))

function Account.deposit(self: Account, amount: number): number
  self.balance += amount
  return self.balance
end

local account = newAccount("checking", 50)
print(account:deposit(25))
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "deposit(25)", 0),
        definition_request(3, uri, source, "self.balance", "self.".len()),
        references_request(4, uri, source, "deposit(25)", 0, true),
    ]);

    assert!(last_published_diagnostics(&output, uri).is_empty());
    assert_definition_text(&output, 2, uri, source, "deposit");
    assert_definition_text(&output, 3, uri, source, "balance");
    assert_eq!(
        response_with_id(&output, 3)["result"]["range"]["start"]["line"],
        4
    );
    assert_reference_texts(&output, 4, source, ["deposit", "deposit"]);
}

#[test]
fn record_symbols_support_definition_references_and_rename() {
    let uri = test_file_uri!("record-navigation.luau");
    let source = r#"type Entity = {
  health: number,
  damage: (Entity, number) -> (),
}

local function damage(entity: Entity, amount: number)
  entity.health -= amount
end

local function new(): Entity
  return { health = 10, damage = damage }
end

local entity = new()
local typed: Entity = entity
print(typed.health)
typed:damage(1)
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "typed.health", "typed.".len()),
        references_request(3, uri, source, "typed.health", "typed.".len(), true),
        prepare_rename_request(4, uri, source, "typed.health", "typed.".len()),
        rename_request(5, uri, source, "typed.health", "typed.".len(), "hitPoints"),
        references_request(6, uri, source, "typed: Entity", "typed: ".len(), true),
        references_request(7, uri, source, "typed:damage", "typed:".len(), true),
    ]);

    assert_definition_text(&output, 2, uri, source, "health");
    assert_reference_texts(&output, 3, source, ["health", "health", "health", "health"]);
    assert_eq!(
        response_with_id(&output, 4)["result"]["placeholder"],
        "health"
    );
    assert_rename_edit_texts(
        &output,
        5,
        uri,
        source,
        ["health", "health", "health", "health"],
        "hitPoints",
    );
    assert_reference_texts(
        &output,
        6,
        source,
        ["Entity", "Entity", "Entity", "Entity", "Entity"],
    );
    assert_reference_texts(&output, 7, source, ["damage", "damage", "damage"]);
}

#[test]
fn signal_graph_returns_typed_calls_and_source_locations() {
    let project = TempProject::new("signal-graph-typed-calls");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = project.uri_for("src/main.tua");
    let uri = uri.as_str();
    let source = r#"local events = signal()
events:declare("player.hit", function(player: string, damage: number) end)
events:on("player.hit", function(player: string, damage: number) end)
events:emit("player.hit", "Ada", 12)
"#;
    project.write("src/main.tua", source);
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        signal_graph_request(2),
    ]);
    let response = response_with_id(&output, 2);
    let event = &response["result"]["events"][0];

    assert_eq!(event["name"], "player.hit");
    assert!(event["id"].as_str().is_some_and(|id| !id.is_empty()));
    assert!(event["bus"]
        .as_str()
        .is_some_and(|bus| bus.contains("events")));
    assert_eq!(event["busUri"], uri);
    assert_eq!(event["schemaConflict"], false);
    assert_eq!(event["resolvedPayload"][0]["name"], "player");
    assert_eq!(event["resolvedPayload"][0]["type"], "string");
    assert_eq!(event["resolvedPayload"][1]["name"], "damage");
    assert_eq!(event["resolvedPayload"][1]["type"], "number");
    assert_eq!(event["calls"].as_array().map(Vec::len), Some(3));
    assert_eq!(event["calls"][0]["role"], "declaration");
    assert_eq!(event["calls"][0]["payload"][0]["name"], "player");
    assert_eq!(event["calls"][0]["payload"][0]["type"], "string");
    assert_eq!(event["calls"][2]["role"], "emit");
    assert_eq!(event["calls"][2]["uri"], uri);
    assert_eq!(event["calls"][2]["range"]["start"]["line"], 3);
    assert_eq!(event["calls"][2]["callRange"]["start"]["line"], 3);
    assert_eq!(event["calls"][2]["insertionPosition"]["line"], 3);
    assert_eq!(event["calls"][2]["insertionPosition"]["character"], 0);
    assert_eq!(event["calls"][2]["inferredPayload"][0]["name"], "arg1");
    assert_eq!(event["calls"][2]["inferredPayload"][0]["type"], "string");
    assert_eq!(event["calls"][2]["inferredPayload"][1]["name"], "arg2");
    assert_eq!(event["calls"][2]["inferredPayload"][1]["type"], "number");
}

#[test]
fn signal_graph_reports_conflicting_payload_schemas() {
    let project = TempProject::new("signal-graph-conflict");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = project.uri_for("src/main.tua");
    let uri = uri.as_str();
    let source = r#"local events = signal()
events:declare("player.hit", function(player: string) end)
events:on("player.hit", function(player: number) end)
"#;
    project.write("src/main.tua", source);
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        signal_graph_request(2),
    ]);
    let response = response_with_id(&output, 2);
    let event = &response["result"]["events"][0];

    assert_eq!(event["name"], "player.hit");
    assert_eq!(event["schemaConflict"], true);
    assert!(event["resolvedPayload"].is_null());
    assert_eq!(event["calls"][0]["payload"][0]["type"], "string");
    assert_eq!(event["calls"][1]["payload"][0]["type"], "number");
    assert_eq!(event["calls"][0]["insertionPosition"]["line"], 1);
    assert_eq!(event["calls"][0]["insertionPosition"]["character"], 0);
}

#[test]
fn adopted_lua_signal_graph_keeps_both_bundled_factory_contracts() {
    let project = TempProject::new("explicit-lua-signal-graph");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = r#"local Signal = require("tuasignal")
local playerSignals = Signal()
local uiSignals = Signal.new()

playerSignals:emit("score", 7)
uiSignals:emit("score", "ready")
playerSignals:on("score", function(value)
  print(value + 1)
end)
uiSignals:on("score", function(value)
  print(string.upper(value))
end)

return { player = playerSignals, ui = uiSignals }
"#;
    project.write("src/main.lua", source);
    let uri = &project.uri_for("src/main.lua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        signal_graph_request(2),
        hover_request(3, uri, source, "value + 1"),
        hover_request(4, uri, source, "value))"),
    ]);
    let reply = response_with_id(&output, 2);
    let events = reply["result"]["events"]
        .as_array()
        .unwrap_or_else(|| panic!("expected native Signal graph: {reply}"));
    assert_eq!(events.len(), 2, "{events:?}");
    for (bus, expected) in [("playerSignals", "number"), ("uiSignals", "string")] {
        let event = events.iter().find(|event| event["bus"] == bus).unwrap();
        assert_eq!(event["name"], "score");
        assert_eq!(event["resolvedPayload"][0]["type"], expected);
        assert_eq!(event["calls"].as_array().map(Vec::len), Some(2));
    }
    assert_hover_contains(&output, 3, "value: number");
    assert_hover_contains(&output, 4, "value: string");
}

#[test]
fn authored_signal_runtime_override_has_no_bundled_bus_identity() {
    let project = TempProject::new("lua-signal-runtime-override");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write(
        "src/tuasignal.lua",
        r#"local Custom = {}

function Custom.new()
  return {
    emit = function(self, event, value)
      print(event, value)
    end,
  }
end

return Custom
"#,
    );
    let source = r#"local Signal = require("tuasignal")
local events = Signal.new()
events:emit("score", 7)
"#;
    project.write("src/main.lua", source);
    let uri = &project.uri_for("src/main.lua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        signal_graph_request(2),
    ]);
    let reply = response_with_id(&output, 2);
    assert_eq!(reply["result"]["events"], json!([]), "{reply}");
}

#[test]
fn signal_event_definition_references_and_rename_share_bus_identity() {
    let project = TempProject::new("signal-bus-navigation");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = project.uri_for("src/main.tua");
    let uri = uri.as_str();
    let source = r#"local events = signal()
local ui = signal()
events:declare("player.hit", function(player: string, damage: number) end)
events:emit("player.hit", "Ada", 12)
ui:declare("player.hit", function(message: string) end)
"#;
    let emit = "events:emit(\"player.hit";
    let event_offset = "events:emit(\"".len();
    project.write("src/main.tua", source);
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        definition_request(2, uri, source, emit, event_offset),
        references_request(3, uri, source, emit, event_offset, true),
        prepare_rename_request(4, uri, source, emit, event_offset),
        rename_request(5, uri, source, emit, event_offset, "player.damaged"),
    ]);
    let definition = response_with_id(&output, 2);
    let references = response_with_id(&output, 3);
    let prepare = response_with_id(&output, 4);

    assert_eq!(definition["result"]["uri"], uri);
    assert_eq!(
        range_text(source, &definition["result"]["range"]),
        "player.hit"
    );
    assert_eq!(references["result"].as_array().map(Vec::len), Some(2));
    assert!(references["result"]
        .as_array()
        .expect("references should be an array")
        .iter()
        .all(|reference| range_text(source, &reference["range"]) == "player.hit"));
    assert_eq!(prepare["result"]["placeholder"], "player.hit");
    assert_eq!(
        range_text(source, &prepare["result"]["range"]),
        "player.hit"
    );
    assert_rename_edit_texts(
        &output,
        5,
        uri,
        source,
        ["player.hit", "player.hit"],
        "player.damaged",
    );
}

#[test]
fn imported_signal_bus_navigates_between_listener_and_emitter_with_project_hover() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/events.luau
return { enemies = signal() }
-- file: src/main.tua
local Events = require("events")
local EnemyEvents = Events.enemies
EnemyEvents:on("<|listener|>duck.hit", function(position: Vec2) end)
-- file: src/combat.tua
local Events = require("events")
local EnemyEvents = Events.enemies
EnemyEvents:emit("<|emitter|>duck.hit", vec2(1, 2))
"#,
    );
    let temp = fixture
        .write_to_temp("cross-file-signal-navigation")
        .expect("fixture should write");
    let main_uri = path_uri(&temp.join("src/main.tua"));
    let combat_uri = path_uri(&temp.join("src/combat.tua"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&main_uri, fixture.source("src/main.tua")),
        did_open(&combat_uri, fixture.source("src/combat.tua")),
        definition_request_at(2, &main_uri, fixture.position("listener")),
        definition_request_at(3, &combat_uri, fixture.position("emitter")),
        hover_request(4, &combat_uri, fixture.source("src/combat.tua"), "duck.hit"),
    ]);

    assert_eq!(response_with_id(&output, 2)["result"]["uri"], combat_uri);
    assert_eq!(response_with_id(&output, 3)["result"]["uri"], main_uri);
    assert!(
        response_with_id(&output, 4)["result"]["contents"]["value"]
            .as_str()
            .is_some_and(|hover| hover.contains("1 listeners, 1 emits")),
        "{:?}",
        response_with_id(&output, 4)
    );
}

#[test]
fn definition_returns_known_alias_function_local_and_table_field_locations() {
    let uri = &standalone_navigation_uri("definition");
    let source = r#"type Vec2 = { x: number, y: number }
type Player = { pos: Vec2, hp: number, alive: boolean? }

local player: Player = {
  pos = { x = 0, y = 0 },
  hp = 10,
}

local function damage(target: Player, amount: number): Player
  target.hp -= amount
  return target
end

damage(player, 2)
player.hp = player.hp - 1
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "player: Player", "player: ".len()),
        definition_request(3, uri, source, "damage(player", 0),
        definition_request(4, uri, source, "damage(player", "damage(".len()),
        definition_request(5, uri, source, "player.hp =", "player.".len()),
    ]);

    assert_definition_text(&output, 2, uri, source, "Player");
    assert_definition_text(&output, 3, uri, source, "damage");
    assert_definition_text(&output, 4, uri, source, "player");
    assert_definition_text(&output, 5, uri, source, "hp");
}

#[test]
fn generic_function_parameter_type_navigates_to_its_binder() {
    let uri = &standalone_navigation_uri("generic-binder-definition");
    let source = r#"local function identity<T>(value: T): T
  return value
end
local _text: string = identity("text")
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "value: T", "value: ".len()),
    ]);

    let definition = response_with_id(&output, 2)["result"].clone();
    assert_eq!(definition["uri"], uri.as_str());
    assert_eq!(range_text(source, &definition["range"]), "T");
    assert_eq!(definition["range"]["start"]["line"], 0);
}

#[test]
fn generic_function_type_parameter_navigation_respects_shadowing_and_rename() {
    let uri = &standalone_navigation_uri("generic-binder-shadowing");
    let source = r#"local function outer<T>(value: T): T
  local function inner<T>(inner_value: T): T
    return inner_value
  end
  local copy: T = value
  return copy
end
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "inner_value: T", "inner_value: ".len()),
        definition_request(3, uri, source, "local copy: T", "local copy: ".len()),
        references_request(4, uri, source, "local copy: T", "local copy: ".len(), true),
        prepare_rename_request(5, uri, source, "local copy: T", "local copy: ".len()),
        rename_request(
            6,
            uri,
            source,
            "local copy: T",
            "local copy: ".len(),
            "OuterValue",
        ),
    ]);

    assert_definition_text(&output, 2, uri, source, "T");
    let inner_definition = response_with_id(&output, 2)["result"].clone();
    assert_eq!(inner_definition["range"]["start"]["line"], 1);
    assert_definition_text(&output, 3, uri, source, "T");
    let outer_definition = response_with_id(&output, 3)["result"].clone();
    assert_eq!(outer_definition["range"]["start"]["line"], 0);

    let references = response_with_id(&output, 4)["result"]
        .as_array()
        .expect("references should be returned")
        .iter()
        .map(|reference| range_text(source, &reference["range"]))
        .collect::<Vec<_>>();
    assert_eq!(references, ["T", "T", "T", "T"]);
    let prepare = response_with_id(&output, 5)["result"].clone();
    assert_eq!(prepare["placeholder"], "T");
    assert_rename_edit_texts(&output, 6, uri, source, ["T", "T", "T", "T"], "OuterValue");
}

#[test]
fn lua_doc_generic_function_binders_support_navigation_references_and_rename() {
    let uri = test_file_uri!("lua-doc-generic-binder-navigation.lua");
    let source = r#"---@generic T
---@param value T
---@return T
local function identity(value)
  return value
end
local _text = identity("text")

---@generic T
---@param value T
---@return T
local function wrap(value)
  return value
end
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(
            2,
            uri,
            source,
            "---@param value T",
            "---@param value ".len(),
        ),
        references_request(3, uri, source, "---@return T", "---@return ".len(), true),
        prepare_rename_request(4, uri, source, "---@return T", "---@return ".len()),
        definition_request_at(
            6,
            uri,
            SourcePosition {
                line: 9,
                column: 13,
            },
        ),
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "textDocument/references",
            "params": {
                "textDocument": { "uri": uri },
                "position": lsp_position(SourcePosition { line: 11, column: 12 }),
                "context": { "includeDeclaration": true }
            }
        }),
        rename_request(
            5,
            uri,
            source,
            "---@param value T",
            "---@param value ".len(),
            "Item",
        ),
    ]);

    assert_definition_text(&output, 2, uri, source, "T");
    let definition = response_with_id(&output, 2)["result"].clone();
    assert_eq!(definition["range"]["start"]["line"], 0);

    let references = response_with_id(&output, 3)["result"]
        .as_array()
        .expect("LuaDoc generic references should be returned");
    let mut reference_lines = references
        .iter()
        .map(|reference| reference["range"]["start"]["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    reference_lines.sort_unstable();
    assert_eq!(reference_lines, [0, 1, 2]);

    let prepare = response_with_id(&output, 4)["result"].clone();
    assert_eq!(prepare["placeholder"], "T");
    assert_rename_edit_texts(&output, 5, uri, source, ["T", "T", "T"], "Item");

    assert_definition_text(&output, 6, uri, source, "T");
    let shadowed_definition = response_with_id(&output, 6)["result"].clone();
    assert_eq!(shadowed_definition["range"]["start"]["line"], 8);
    let shadowed_references = response_with_id(&output, 7)["result"]
        .as_array()
        .expect("shadowed LuaDoc generic references should be returned");
    let mut shadowed_reference_lines = shadowed_references
        .iter()
        .map(|reference| reference["range"]["start"]["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    shadowed_reference_lines.sort_unstable();
    assert_eq!(shadowed_reference_lines, [8, 9, 10]);
}

#[test]
fn stock_lua_generic_binders_use_current_comment_spans_without_a_type_check() {
    let source = r#"local serial = 1ULL

---@generic T, Other
---@param value {literal: "🕹T", item:T, external: External.T, T: boolean} # T in prose
---@return T
local function first(value)
  return value.item
end

---@generic T
---@param value T
---@return T
local function second(value)
  return value
end

return { first = first, second = second, serial = serial }
"#;
    for (mode, config) in [
        ("stock", Some("source = \"src\"\n")),
        ("adopted", Some("language = \"luau\"\nsource = \"src\"\n")),
        ("standalone", None),
    ] {
        let project = TempProject::new(&format!("{mode}-generic-navigation"));
        let path = if let Some(config) = config {
            project.write("workspace/tua.toml", config);
            "workspace/src/main.lua"
        } else {
            project.write("workspace/tua.toml", "language = \"luau\"\n");
            "main.lua"
        };
        project.write(path, source);
        let uri = project.uri_for(path);
        let mut server = TestServer::new();
        server.send(initialize_with_pull_diagnostics(
            1,
            project.uri_for("workspace"),
            false,
        ));
        server.send(did_open(&uri, source));
        server.send(cache_stats_request(2));
        server.send(definition_request(3, &uri, source, "item:T", "item:".len()));
        server.send(references_request(
            4,
            &uri,
            source,
            "item:T",
            "item:".len(),
            false,
        ));
        server.send(document_highlight_request(
            5,
            &uri,
            source,
            "item:T",
            "item:".len(),
        ));
        server.send(prepare_rename_request(
            6,
            &uri,
            source,
            "item:T",
            "item:".len(),
        ));
        server.send(rename_request(
            7,
            &uri,
            source,
            "item:T",
            "item:".len(),
            "Item",
        ));
        server.send(rename_request(
            8,
            &uri,
            source,
            "item:T",
            "item:".len(),
            "Other",
        ));
        server.send(cache_stats_request(9));

        let output = server.output();
        assert_definition_text(output, 3, &uri, source, "T");
        assert_eq!(
            response_with_id(output, 3)["result"]["range"]["start"]["line"],
            2
        );
        let references = response_with_id(output, 4)["result"].as_array().unwrap();
        assert_eq!(references.len(), 2, "{mode}: {references:?}");
        assert_eq!(references[0]["range"]["start"]["line"], 3);
        assert_eq!(references[1]["range"]["start"]["line"], 4);
        let highlights = response_with_id(output, 5)["result"].as_array().unwrap();
        assert_eq!(highlights.len(), 3, "{mode}: {highlights:?}");
        let expected_ranges = [
            ("---@generic T", "---@generic ".len()),
            ("item:T", "item:".len()),
            ("---@return T", "---@return ".len()),
        ]
        .map(|(needle, offset)| {
            json!({
                "start": lsp_position_with_offset(source, needle, offset),
                "end": lsp_position_with_offset(source, needle, offset + 1),
            })
        });
        let prepare = &response_with_id(output, 6)["result"];
        assert_eq!(prepare["placeholder"], "T");
        assert_eq!(prepare["range"], expected_ranges[1], "{mode}");
        assert_eq!(references[0]["range"], expected_ranges[1], "{mode}");
        assert_eq!(references[1]["range"], expected_ranges[2], "{mode}");
        let edits = response_with_id(output, 7)["result"]["changes"][&uri]
            .as_array()
            .unwrap();
        assert_eq!(edits.len(), expected_ranges.len(), "{mode}");
        for (edit, expected) in edits.iter().zip(&expected_ranges) {
            assert_eq!(edit["range"], *expected, "{mode}: {edit}");
            assert_eq!(edit["newText"], "Item", "{mode}: {edit}");
        }
        assert_eq!(response_with_id(output, 8)["error"]["code"], -32803);

        let before = &response_with_id(output, 2)["result"];
        let after = &response_with_id(output, 9)["result"];
        assert_eq!(
            before["typeEnvironment"], after["typeEnvironment"],
            "{mode}"
        );
        assert_eq!(before["requireEdges"], after["requireEdges"], "{mode}");

        server.send(hover_request(12, &uri, source, "generic T, Other"));
        server.send(hover_request(13, &uri, source, "serial }"));
        server.send(definition_request(14, &uri, source, "serial }", 0));
        server.send(completion_request(16, &uri, source, "---@gen"));
        assert_hover_contains(server.output(), 12, "---@generic");
        assert_hover_contains(server.output(), 13, "serial: TuaLuaJitCdata");
        assert_definition_text(server.output(), 14, &uri, source, "serial");
        assert_completion_labels(server.output(), 16, ["generic"]);
        assert_eq!(
            response_with_id(server.output(), 14)["result"]["range"]["start"]["line"],
            0,
            "{mode}"
        );

        let edited = format!("-- unsaved overlay\n{source}");
        server.send(did_change(&uri, &edited, 2));
        server.send(definition_request(
            10,
            &uri,
            &edited,
            "item:T",
            "item:".len(),
        ));
        let output = server.output();
        assert_definition_text(output, 10, &uri, &edited, "T");
        assert_eq!(
            response_with_id(output, 10)["result"]["range"]["start"]["line"],
            3
        );
        let inert = r#"--[=[
---@generic Fake
---@param value Fake
local function fake(value)
  return value
end
]=]

return { score = 1 }
"#;
        server.send(did_change(&uri, inert, 3));
        server.send(definition_request(
            11,
            &uri,
            inert,
            "value Fake",
            "value ".len(),
        ));
        let reply = response_with_id(server.output(), 11);
        assert!(reply.get("error").is_none(), "{mode}: {reply}");
        assert!(reply["result"].is_null(), "{mode}: {reply}");

        server.send(did_change(&uri, "local serial = 1ULL\nprint(serial)\n", 4));
        server.send(text_document_diagnostic_request(15, &uri));
        let report = response_with_id(server.output(), 15);
        assert_eq!(report["result"]["items"], json!([]), "{mode}: {report}");
    }
}

#[test]
fn definition_and_references_resolve_inferred_local_table_fields() {
    let uri = &standalone_navigation_uri("inferred-table-field");
    let source = r#"local counts = { count = 0 }
local function add(amount: number)
  counts.count += amount
  return counts.count
end

counts.count = 1
print(add(2))
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "counts.count = 1", "counts.".len()),
        references_request(3, uri, source, "counts.count = 1", "counts.".len(), true),
    ]);

    assert!(last_published_diagnostics(&output, uri).is_empty());
    assert_definition_text(&output, 2, uri, source, "count");
    assert_reference_texts(&output, 3, source, ["count", "count", "count", "count"]);
}

#[test]
fn typed_resource_members_resolve_to_source_assets() {
    let project = TempProject::new("typed-resource-navigation");
    let main = r#"local assets = Assets.new("assets")
local owner = Scope.new()
local view = assets:scope(owner)
local player: Image = view.sprites.player
local duplicate: Image = view["same.png"]
return player, duplicate
"#;
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write("src/main.tua", main);
    project.write("src/assets/sprites/player.png", "");
    project.write("src/assets/same.png", "");
    project.write("src/assets/same.jpg", "");
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, main));
    server.send(definition_request(
        2,
        &uri,
        main,
        "view.sprites.player",
        "view.sprites.".len(),
    ));
    server.send(definition_request(3, &uri, main, "same.png", 1));
    assert_eq!(
        response_with_id(server.output(), 2)["result"]["uri"],
        project.uri_for("src/assets/sprites/player.png"),
    );
    assert_eq!(
        response_with_id(server.output(), 3)["result"]["uri"],
        project.uri_for("src/assets/same.png"),
    );
}

#[test]
fn typed_resource_completion_offers_members_and_directories() {
    let project = TempProject::new("typed-resource-completion");
    let main = r#"local assets = Assets.new("assets")
local tiles = assets.area3.
local other = Assets.new("")
return tiles, other
"#;
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write("src/main.tua", main);
    // More directories than one constructor overload each would allow.
    for index in 0..12 {
        project.write(&format!("src/assets/area{index}/tile.png"), "");
    }
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, main));
    server.send(completion_request(2, &uri, main, "assets.area3."));
    server.send(completion_request(3, &uri, main, "Assets.new(\""));
    let members = completion_labels(server.output(), 2);
    assert!(members.contains(&"tile"), "{members:?}");
    let directories = completion_labels(server.output(), 3);
    for directory in [".", "assets", "assets/area0", "assets/area11"] {
        assert!(directories.contains(&directory), "{directories:?}");
    }
    assert_eq!(directories.len(), 14, "{directories:?}");
    let typed = "local partial = Assets.new(\"assets/ar\")\nreturn partial\n";
    server.send(did_change(&uri, typed, 2));
    server.send(completion_request(4, &uri, typed, "Assets.new(\"assets/ar"));
    let result = &response_with_id(server.output(), 4)["result"];
    let items = result
        .as_array()
        .or_else(|| result["items"].as_array())
        .unwrap();
    let item = items
        .iter()
        .find(|item| item["label"] == "assets/area11")
        .unwrap_or_else(|| panic!("{items:?}"));
    // The edit replaces the whole literal, so editors filter what was typed
    // from its opening quote against the quoted value.
    assert_eq!(
        range_text(typed, &item["textEdit"]["range"]),
        "\"assets/ar\""
    );
    assert_eq!(item["textEdit"]["newText"], "\"assets/area11\"");
    assert_eq!(item["filterText"], "\"assets/area11\"");

    // A member written as a bracket string is a property, not a value.
    let bracket = "local assets = Assets.new(\"assets\")\nreturn assets[\"ar\"]\n";
    server.send(did_change(&uri, bracket, 3));
    server.send(completion_request(5, &uri, bracket, "assets[\"ar"));
    let members = completion_labels(server.output(), 5);
    assert!(members.contains(&"area11"), "{members:?}");
}

#[test]
fn definition_and_references_resolve_asset_paths() {
    let project = TempProject::new("asset-navigation");
    let main = r#"local player = image "assets/player.png"

do
  local function image(path)
    return path
  end
  print(image("assets/player.png"))
end

return player
"#;
    let ui = r#"local portrait = love.graphics.newImage("assets/player.png")
return portrait
"#;

    project.write(
        "tua.toml",
        "language = 'luau'\nsource = '.'\ntarget = 'love11-luajit'\n",
    );
    project.write("main.tua", main);
    project.write("ui.lua", ui);
    project.write("assets/player.png", "");
    project.write("assets/other.png", "");

    let main_uri = project.uri_for("main.tua");
    let ui_uri = project.uri_for("ui.lua");
    let asset_uri = project.uri_for("assets/player.png");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&main_uri, main));
    server.send(definition_request(
        2,
        &main_uri,
        main,
        "assets/player.png",
        0,
    ));
    server.send(references_request(
        3,
        &main_uri,
        main,
        "assets/player.png",
        0,
        true,
    ));
    let definition = &response_with_id(server.output(), 2)["result"];
    let references = response_with_id(server.output(), 3)["result"]
        .as_array()
        .expect("asset references should be an array");

    assert_eq!(definition["uri"], asset_uri);
    assert_eq!(
        definition["range"]["start"],
        json!({"line": 0, "character": 0})
    );
    assert_eq!(references.len(), 2);
    assert_reference_texts_for_uri(
        server.output(),
        3,
        &main_uri,
        main,
        [r#""assets/player.png""#],
    );
    assert_reference_texts_for_uri(server.output(), 3, &ui_uri, ui, [r#""assets/player.png""#]);

    let edited = ui.replace("assets/player.png", "assets/other.png");
    server.send(did_open(&ui_uri, &edited));
    server.send(references_request(
        4,
        &main_uri,
        main,
        "assets/player.png",
        0,
        false,
    ));
    let reply = response_with_id(server.output(), 4);
    assert_eq!(reply["result"].as_array().map(Vec::len), Some(1), "{reply}");
    assert_reference_texts_for_uri(
        server.output(),
        4,
        &main_uri,
        main,
        [r#""assets/player.png""#],
    );
    server.send(references_request(
        5,
        &ui_uri,
        &edited,
        "assets/other.png",
        0,
        false,
    ));
    let reply = response_with_id(server.output(), 5);
    assert_eq!(reply["result"].as_array().map(Vec::len), Some(1), "{reply}");
    assert_reference_texts_for_uri(
        server.output(),
        5,
        &ui_uri,
        &edited,
        [r#""assets/other.png""#],
    );

    server.send(did_close(&ui_uri));
    server.send(references_request(
        6,
        &main_uri,
        main,
        "assets/player.png",
        0,
        false,
    ));
    assert_eq!(
        response_with_id(server.output(), 6)["result"],
        response_with_id(server.output(), 3)["result"]
    );

    let stock = r#"local counter = 1ULL
local portrait = love.graphics.newImage("assets/player.png")
return { portrait, counter }
"#;
    server.send(did_open(&ui_uri, stock));
    server.send(definition_request(
        7,
        &ui_uri,
        stock,
        "assets/player.png",
        0,
    ));
    assert_eq!(
        response_with_id(server.output(), 7)["result"]["uri"],
        asset_uri
    );
    server.send(hover_request(8, &ui_uri, stock, "assets/player.png"));
    assert_hover_contains(server.output(), 8, "asset `assets/player.png`");

    server.send(references_request(
        9,
        &main_uri,
        main,
        "assets/player.png",
        0,
        false,
    ));
    server.send(references_request(
        10,
        &ui_uri,
        stock,
        "assets/player.png",
        0,
        false,
    ));
    let reply = response_with_id(server.output(), 9);
    assert_eq!(reply["result"].as_array().map(Vec::len), Some(2), "{reply}");
    assert_eq!(
        response_with_id(server.output(), 10)["result"],
        reply["result"]
    );
    assert_reference_texts_for_uri(
        server.output(),
        9,
        &main_uri,
        main,
        [r#""assets/player.png""#],
    );
    assert_reference_texts_for_uri(
        server.output(),
        9,
        &ui_uri,
        stock,
        [r#""assets/player.png""#],
    );
}

#[test]
fn stock_luajit_asset_navigation_in_marker_free_project() {
    let project = TempProject::new("stock-luajit-asset-navigation");
    project.write("tua.toml", "source = 'src'\ntarget = 'love11-luajit'\n");
    project.write("src/assets/player.png", "");
    let main = r#"local texture = love.graphics.newImage("assets/player.png")
return texture
"#;
    let opaque = r#"local frame = 1ULL
local texture = love.graphics.newImage("assets/player.png")
return { texture, frame }
"#;
    project.write("src/main.lua", main);
    project.write("src/counter.lua", opaque);
    let main_uri = project.uri_for("src/main.lua");
    let opaque_uri = project.uri_for("src/counter.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&main_uri, main));
    server.send(did_open(&opaque_uri, opaque));
    server.send(definition_request(
        2,
        &opaque_uri,
        opaque,
        "assets/player.png",
        0,
    ));
    assert_eq!(
        response_with_id(server.output(), 2)["result"]["uri"],
        project.uri_for("src/assets/player.png")
    );
    server.send(references_request(
        3,
        &main_uri,
        main,
        "assets/player.png",
        0,
        false,
    ));
    server.send(references_request(
        4,
        &opaque_uri,
        opaque,
        "assets/player.png",
        0,
        false,
    ));
    let reply = response_with_id(server.output(), 3);
    assert_eq!(reply["result"].as_array().map(Vec::len), Some(2), "{reply}");
    assert_eq!(
        response_with_id(server.output(), 4)["result"],
        reply["result"]
    );
    assert_reference_texts_for_uri(
        server.output(),
        3,
        &main_uri,
        main,
        [r#""assets/player.png""#],
    );
    assert_reference_texts_for_uri(
        server.output(),
        3,
        &opaque_uri,
        opaque,
        [r#""assets/player.png""#],
    );
}

#[test]
fn definition_returns_global_function_location() {
    let uri = &standalone_navigation_uri("global-definition");
    let source = r#"function test(a: boolean)
  return ""
end

test(false)
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "test(false", 0),
    ]);

    assert_definition_text(&output, 2, uri, source, "test");
}
#[test]
fn definition_returns_self_index_instance_method_location() {
    let uri = &standalone_navigation_uri("metatable-method-definition");
    let source = r#"local Account = {}
Account.__index = Account

function Account:deposit(amount)
  self.balance = self.balance + amount
end

local account = setmetatable({ name = "checking", balance = 50 }, Account)
account:deposit(25)
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "deposit(25)", 0),
    ]);

    assert_definition_text(&output, 2, uri, source, "deposit");
}
#[test]
fn definition_returns_virtual_love_builtin_locations() {
    let temp = TempProject::new("love-builtin-definition");
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let uri = &temp.uri_for("src/main.tua");
    let source = r#"local player = love.graphics.newImage("assets/player.png")
player:setFilter("nearest")

local fake = { setFilter = function(_mode: string) end }
fake.setFilter("nearest")
"#;
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(uri, source));
    server.send(definition_request(2, uri, source, "newImage", 0));
    server.send(definition_request(3, uri, source, "setFilter", 0));

    let constructor = response_with_id(server.output(), 2)["result"].clone();
    let method = response_with_id(server.output(), 3)["result"].clone();

    assert_eq!(
        constructor["uri"],
        "tua:/builtins/love.graphics.newImage.tua"
    );
    assert_eq!(method["uri"], "tua:/builtins/Image.setFilter.tua");

    server.send(builtin_document_request(
        4,
        "tua:/builtins/Image.setFilter.tua",
    ));

    let document = response_with_id(server.output(), 4)["result"]
        .as_str()
        .expect("builtin document should be returned");

    assert!(document.contains("function Image:setFilter"));
    assert!(document.contains("Sets the filter mode used when scaling the Image"));
    assert!(document.contains("LOVE wiki: https://love2d.org/wiki/Image:setFilter"));
    assert_eq!(range_text(document, &method["range"]), "setFilter");
    let declaration_line = method["range"]["start"]["line"].as_u64().unwrap() as usize;
    assert!(document
        .lines()
        .nth(declaration_line)
        .is_some_and(|line| line.starts_with("function Image:setFilter")));

    server.send(definition_request(
        5,
        uri,
        source,
        "fake.setFilter",
        "fake.".len(),
    ));
    assert_definition_text(server.output(), 5, uri, source, "setFilter");
    server.send(hover_request(6, uri, source, "setFilter(\"nearest\")"));
    assert_hover_contains(server.output(), 6, "filter mode");
}

#[test]
fn helper_configuration_hover_and_definition_share_semantic_schema_targets() {
    let project = TempProject::new("helper-configuration-navigation");
    let source = r#"local game = store({ score = 0 })
game:watch("score", function(score)
  print(score)
end)

local Player = spriteSheet({
  image = "assets/player.png",
  frame = { width = 16, height = 16 },
  animations = {
    idle = {
      from = 0,
      to = 3,
      fps = 8,
      onLoop = function(animation, loops)
        print(loops)
      end,
    },
  },
})

local other = { width = "wide" }
return { Player, other }
"#;
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write("src/main.tua", source);
    project.write("src/assets/player.png", "");
    let main_uri = project.uri_for("src/main.tua");
    let uri = main_uri.as_str();
    let mut server = TestServer::new();

    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(uri, source));
    server.send(hover_request(2, uri, source, "image ="));
    server.send(hover_request(3, uri, source, "width ="));
    server.send(hover_request(4, uri, source, "loops)\n      end"));
    server.send(hover_request(5, uri, source, "\"score\", function"));
    server.send(definition_request(6, uri, source, "image =", 0));
    server.send(definition_request(7, uri, source, "\"score\", function", 0));
    let image_schema = "tua:/builtins/SpriteSheetConfig.image.luau";
    let frame_schema = "tua:/builtins/SpriteFrameConfig.width.luau";
    let fps_schema = "tua:/builtins/SpriteAnimationConfig.fps.luau";
    server.send(builtin_document_request(8, image_schema));
    server.send(definition_request(9, uri, source, "width = 16", 0));
    server.send(definition_request(10, uri, source, "fps = 8", 0));
    server.send(definition_request(11, uri, source, "width = \"wide\"", 0));

    assert_hover_contains(server.output(), 2, "(field) image: string");
    assert_hover_contains(server.output(), 3, "(field) width: number");
    assert_hover_contains(server.output(), 4, "loops: number");
    assert_hover_contains(server.output(), 5, "\"score\": number");
    assert_definition_text(server.output(), 7, uri, source, "score");

    let document = response_with_id(server.output(), 8)["result"]
        .as_str()
        .expect("builtin schema document should be returned");
    assert!(document.contains("type SpriteSheetConfig"));
    assert!(document.contains("read image: string"));
    assert_definition_text(server.output(), 6, image_schema, document, "image");
    assert_definition_text(server.output(), 9, frame_schema, document, "width");
    assert_definition_text(server.output(), 10, fps_schema, document, "fps");
    assert_ne!(
        response_with_id(server.output(), 11)["result"]["uri"],
        frame_schema
    );
}

#[test]
fn definition_recovers_when_an_unrelated_line_is_incomplete() {
    let uri = &standalone_navigation_uri("recovered-definition");
    let source = r#"type Player = { hp: number }
local player: Player = { hp = 10 }
local hp = player.hp

local function inspect(alive: boolean)
  return alive
end

print(inspect(false), hp)
"#;
    let incomplete = source.replace(
        "\n\nlocal function inspect",
        "\nlocal _unfinished = player.\nlocal function inspect",
    );
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    server.send(definition_request(2, uri, source, "inspect(false)", 0));
    server.send(did_change(uri, &incomplete, 2));
    server.send(definition_request(3, uri, &incomplete, "inspect(false)", 0));
    let output = server.output();

    assert_eq!(
        diagnostic_codes(&last_published_diagnostics(output, uri)),
        ["TL0001"]
    );
    assert_definition_text(output, 2, uri, source, "inspect");
    assert_definition_text(output, 3, uri, &incomplete, "inspect");
    assert_eq!(
        response_with_id(output, 2)["result"],
        response_with_id(output, 3)["result"]
    );

    let with_real_key = incomplete.replace(
        "local _unfinished = player.",
        "local invalid = player[\"%error-id%\"]\nlocal _unfinished = player.",
    );
    server.send(did_change(uri, &with_real_key, 3));
    let diagnostics = last_published_diagnostics(server.output(), uri);
    assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    let key_error = diagnostics
        .iter()
        .find(|item| item["code"] == "TL1100")
        .unwrap();
    assert_eq!(
        range_text(&with_real_key, &key_error["range"]),
        "player[\"%error-id%\"]"
    );
}
#[test]
fn definition_returns_cross_file_module_and_export_locations() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Player = require("<|module|>player")
local Legacy = require("legacy")

local player = Player.<|tua_export|>makePlayer()
local clamped = Legacy.<|lua_export|>clamp(10, 0, 20)
-- file: src/player.tua
local function makePlayer()
  return { hp = 10 }
end

return {
  makePlayer = makePlayer,
}
-- file: src/legacy.lua
return {
  clamp = function(value, min, max)
    return value
  end,
}
"#,
    );
    let temp = fixture
        .write_to_temp("cross-file-definition")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let player = fixture.source("src/player.tua");
    let legacy = fixture.source("src/legacy.lua");

    let main_uri = path_uri(&temp.join("src/main.tua"));
    let player_uri = path_uri(&temp.join("src/player.tua"));
    let legacy_uri = path_uri(&temp.join("src/legacy.lua"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&main_uri, main),
        definition_request_at(2, &main_uri, fixture.position("module")),
        definition_request_at(3, &main_uri, fixture.position("tua_export")),
        definition_request_at(4, &main_uri, fixture.position("lua_export")),
    ]);

    assert_eq!(
        response_with_id(&output, 2)["result"],
        module_entry_location(&player_uri)
    );
    assert_definition_text(&output, 3, &player_uri, player, "makePlayer");
    assert_definition_text(&output, 4, &legacy_uri, legacy, "clamp");
}

#[test]
fn editor_regression_definition_keeps_disk_backed_required_module_after_close() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Player = require("<|module|>player")
local player = Player.<|export|>makePlayer()
-- file: src/player.tua
local function makePlayer()
  return { hp = 10 }
end

return {
  makePlayer = makePlayer,
}
"#,
    );
    let temp = fixture
        .write_to_temp("closed-required-module-definition")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let player = fixture.source("src/player.tua");
    let main_uri = path_uri(&temp.join("src/main.tua"));
    let player_uri = path_uri(&temp.join("src/player.tua"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&player_uri, player),
        did_close(&player_uri),
        did_open(&main_uri, main),
        definition_request_at(2, &main_uri, fixture.position("module")),
        definition_request_at(3, &main_uri, fixture.position("export")),
    ]);

    assert_eq!(
        response_with_id(&output, 2)["result"],
        module_entry_location(&player_uri)
    );
    assert_definition_text(&output, 3, &player_uri, player, "makePlayer");
}

fn module_entry_location(uri: &str) -> Value {
    json!({"uri":uri,"range":{
        "start":{"line":0,"character":0},
        "end":{"line":0,"character":0}
    }})
}

#[test]
fn definition_returns_imported_module_and_export_locations() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Player = require("<|module|>./player")

local player = Player.<|export|>makePlayer()
-- file: src/player.tua
local function makePlayer()
  return { hp = 10 }
end

return {
  makePlayer = makePlayer,
}
"#,
    );
    let temp = fixture
        .write_to_temp("cross-file-import-definition")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let player = fixture.source("src/player.tua");

    let main_uri = path_uri(&temp.join("src/main.tua"));
    let player_uri = path_uri(&temp.join("src/player.tua"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&main_uri, main),
        definition_request_at(2, &main_uri, fixture.position("module")),
        definition_request_at(3, &main_uri, fixture.position("export")),
    ]);

    assert_eq!(
        response_with_id(&output, 2)["result"],
        module_entry_location(&player_uri)
    );
    assert_definition_text(&output, 3, &player_uri, player, "makePlayer");
}
#[test]
fn type_definition_returns_local_and_cross_file_type_locations() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Types = require("types")

type Player = {
  <|local_hp_def|>hp<|/local_hp_def|>: number,
}

local <|local_decl|>player: <|local_annotation|>Player = { hp = 10 }
local copied = <|local_usage|>player
player.<|local_hp_ref|>hp = 12
local imported: Types.<|remote_type|>Enemy = { hp = 20 }
-- file: src/types.luau
export type Enemy = {
  hp: number,
}

return {}
"#,
    );
    let temp = fixture
        .write_to_temp("type-definition-lsp")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let types = fixture.source("src/types.luau");
    let main_uri = path_uri(&temp.join("src/main.tua"));
    let types_uri = path_uri(&temp.join("src/types.luau"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&main_uri, main),
        type_definition_request_at(2, &main_uri, fixture.position("local_decl")),
        type_definition_request_at(3, &main_uri, fixture.position("local_annotation")),
        type_definition_request_at(4, &main_uri, fixture.position("local_usage")),
        type_definition_request_at(5, &main_uri, fixture.position("local_hp_ref")),
        type_definition_request_at(6, &main_uri, fixture.position("remote_type")),
    ]);

    assert_definition_text(&output, 2, &main_uri, main, "Player");
    assert_definition_text(&output, 3, &main_uri, main, "Player");
    assert_definition_text(&output, 4, &main_uri, main, "Player");
    assert_definition_text(&output, 5, &main_uri, main, "hp");
    assert_definition_text(&output, 6, &types_uri, types, "Enemy");
}

#[test]
fn imported_type_namespaces_agree_across_diagnostics_hover_completion_and_navigation() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Types = require("./types")

local player: Types.<|type_ref|>Player = { health = 100, name = "Ada" }
local selected = player.health
local copied = <|hover|>player
-- file: src/types.luau
export type <|type_def|>Player<|/type_def|> = {
  health: number,
  name: string,
}

return {}
"#,
    );
    let temp = fixture
        .write_to_temp("named-type-import-lsp-surfaces")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let types = fixture.source("src/types.luau");
    let main_uri = path_uri(&temp.join("src/main.tua"));
    let types_uri = path_uri(&temp.join("src/types.luau"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&main_uri, main),
        hover_request(2, &main_uri, main, "player\n"),
        completion_request(3, &main_uri, main, "local selected = player."),
        type_definition_request_at(4, &main_uri, fixture.position("type_ref")),
    ]);

    for publication in diagnostics_publications(&output, &main_uri) {
        assert!(publication["params"]["diagnostics"]
                .as_array()
                .expect("diagnostics should be an array")
                .is_empty(),
            "imported type should not produce a transient unknown-type diagnostic: {publication:#?}"
        );
    }
    assert!(
        hover_contents(&output, 2).contains("player: Player"),
        "hover should use the imported type: {}",
        hover_contents(&output, 2)
    );
    assert_eq!(completion_labels(&output, 3), ["health", "name"]);
    assert_eq!(
        completion_with_label(&output, 3, "health")["detail"],
        "number"
    );
    assert_eq!(
        completion_with_label(&output, 3, "name")["detail"],
        "string"
    );
    assert_definition_text(&output, 4, &types_uri, types, "Player");
}

#[test]
fn stock_luajit_lexical_definitions_follow_the_current_authored_scopes() {
    let source = "local value = 1ULL\n\
                  do\n  local value = 2ULL\n  print(\"🧪\", value)\nend\n\
                  return value\n";
    for marker in ["", "language = \"luau\"\n"] {
        let project = TempProject::new("stock-luajit-lexical-definitions");
        project.write(
            "tua.toml",
            &format!("{marker}source = \"src\"\ntarget = \"luajit\"\n"),
        );
        project.write("src/main.lua", source);
        let uri = project.uri_for("src/main.lua");
        let mut server = TestServer::new();
        server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), false));
        server.send_without_drain(did_open(&uri, source));
        server.send_without_drain(cache_stats_request(2));
        server.send_without_drain(definition_request(
            3,
            &uri,
            source,
            "print(\"🧪\", value)",
            "print(\"🧪\", va".len(),
        ));
        server.send_without_drain(definition_request(4, &uri, source, "return value", 9));
        assert_definition_text(server.output(), 3, &uri, source, "value");
        assert_definition_text(server.output(), 4, &uri, source, "value");
        assert_eq!(
            response_with_id(server.output(), 3)["result"]["range"]["start"]["line"],
            2
        );
        assert_eq!(
            response_with_id(server.output(), 4)["result"]["range"]["start"]["line"],
            0
        );
        server.send_without_drain(cache_stats_request(5));
        assert_eq!(
            response_with_id(server.output(), 2)["result"]["typeEnvironment"],
            response_with_id(server.output(), 5)["result"]["typeEnvironment"],
        );

        let edited = source
            .replace("value = 2ULL", "nested = 2ULL")
            .replace("🧪\", value", "🧪\", nested");
        server.send_without_drain(did_change(&uri, &edited, 2));
        server.send_without_drain(definition_request(
            6,
            &uri,
            &edited,
            "print(\"🧪\", nested)",
            "print(\"🧪\", ne".len(),
        ));
        assert_definition_text(server.output(), 6, &uri, &edited, "nested");
    }
}

#[test]
fn stock_luajit_local_editor_queries_respect_shadowing_and_capture() {
    let source = "local value = 1ULL\n\
                  do\n  local value = 2ULL\n  print(\"🧪\", value)\nend\n\
                  return value\n";
    let use_site = "print(\"🧪\", value)";
    let offset = "print(\"🧪\", va".len();
    for marker in ["", "language = \"luau\"\n"] {
        let project = TempProject::new("stock-luajit-lexical-queries");
        project.write(
            "tua.toml",
            &format!("{marker}source = \"src\"\ntarget = \"luajit\"\n"),
        );
        project.write("src/main.lua", source);
        let uri = project.uri_for("src/main.lua");
        let mut server = TestServer::new();
        server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), false));
        server.send_without_drain(did_open(&uri, source));
        server.send_without_drain(references_request(2, &uri, source, use_site, offset, true));
        server.send_without_drain(references_request(3, &uri, source, use_site, offset, false));
        server.send_without_drain(document_highlight_request(
            4, &uri, source, use_site, offset,
        ));
        server.send_without_drain(prepare_rename_request(5, &uri, source, use_site, offset));
        server.send_without_drain(rename_request(6, &uri, source, use_site, offset, "nested"));
        server.send_without_drain(rename_request(7, &uri, source, use_site, offset, "print"));

        let result = |id| &response_with_id(server.output(), id)["result"];
        let references = result(2).as_array().expect("local references");
        assert_eq!(
            json!(references),
            json!([
                {"uri":uri,"range":{"start":{"line":2,"character":8},"end":{"line":2,"character":13}}},
                {"uri":uri,"range":{"start":{"line":3,"character":14},"end":{"line":3,"character":19}}}
            ])
        );
        assert_eq!(result(3), &json!([references[1]]));
        let highlights = result(4).as_array().expect("local highlights");
        assert_eq!(highlights.len(), 2);
        for (highlight, reference) in highlights.iter().zip(references) {
            assert_eq!(highlight["range"], reference["range"]);
        }
        assert_eq!(result(5)["placeholder"], "value");
        assert_eq!(result(5)["range"], references[1]["range"]);
        let edits = result(6)["changes"][&uri]
            .as_array()
            .expect("lexical edits");
        assert_eq!(edits.len(), 2);
        for (edit, reference) in edits.iter().zip(references) {
            assert_eq!(edit["newText"], "nested");
            assert_eq!(edit["range"], reference["range"]);
        }
        assert!(result(7).is_null());
        assert_eq!(
            response_with_id(server.output(), 7)["error"]["code"],
            -32803
        );

        let edited = source
            .replace("value = 2ULL", "nested = 2ULL")
            .replace("🧪\", value", "🧪\", nested");
        server.send_without_drain(did_change(&uri, &edited, 2));
        server.send_without_drain(references_request(
            8,
            &uri,
            &edited,
            "print(\"🧪\", nested)",
            offset,
            true,
        ));
        let refreshed = response_with_id(server.output(), 8)["result"]
            .as_array()
            .expect("current local references");
        assert_eq!(
            json!(refreshed),
            json!([
                {"uri":uri,"range":{"start":{"line":2,"character":8},"end":{"line":2,"character":14}}},
                {"uri":uri,"range":{"start":{"line":3,"character":14},"end":{"line":3,"character":20}}}
            ])
        );
    }
}

#[test]
fn annotation_type_navigation_and_partial_tag_hover_follow_unsaved_edits() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.lua
local LuaDocTypes = require("lua_doc_types")

---@param enemy LuaDocTypes.<|param_enemy|>Enemy
---@return LuaDocTypes.<|return_enemy|>Enemy
local function clone(enemy)
    return enemy
end
-- file: src/lua_doc_types.lua
---@class Enemy
local Enemy = {}
---@class Boss
local Boss = {}
return { Enemy = Enemy, Boss = Boss }
"#,
    );
    let temp = fixture
        .write_to_temp("annotation-type-editing-matrix")
        .expect("fixture should write");
    let main = fixture.source("src/main.lua");
    let types = fixture.source("src/lua_doc_types.lua");
    let main_uri = path_uri(&temp.join("src/main.lua"));
    let type_uri = path_uri(&temp.join("src/lua_doc_types.lua"));
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, path_uri(temp.path())));
    server.send(did_open(&main_uri, main));
    server.send(definition_request_at(
        2,
        &main_uri,
        fixture.position("param_enemy"),
    ));
    server.send(definition_request_at(
        3,
        &main_uri,
        fixture.position("return_enemy"),
    ));
    server.send(hover_request(4, &main_uri, main, "Enemy"));
    assert_definition_text(server.output(), 2, &type_uri, types, "Enemy");
    assert_definition_text(server.output(), 3, &type_uri, types, "Enemy");
    assert_hover_contains(server.output(), 4, "LuaDocTypes.Enemy");

    let edited_fixture = Fixture::parse(
        r#"-- file: src/main.lua
local LuaDocTypes = require("lua_doc_types")

---@param enemy LuaDocTypes.<|param_boss|>Boss
---@return LuaDocTypes.<|return_boss|>Boss
local function clone(enemy)
    return enemy
end
"#,
    );
    let edited = edited_fixture.source("src/main.lua");
    server.send(did_change(&main_uri, edited, 2));
    server.send(definition_request_at(
        5,
        &main_uri,
        edited_fixture.position("param_boss"),
    ));
    server.send(definition_request_at(
        6,
        &main_uri,
        edited_fixture.position("return_boss"),
    ));
    server.send(hover_request(7, &main_uri, edited, "Boss"));
    assert_definition_text(server.output(), 5, &type_uri, types, "Boss");
    assert_definition_text(server.output(), 6, &type_uri, types, "Boss");
    assert_hover_contains(server.output(), 7, "LuaDocTypes.Boss");

    let partial = edited.replace("---@param enemy LuaDocTypes.Boss", "---@param enemy");
    server.send(did_change(&main_uri, &partial, 3));
    server.send(hover_request(8, &main_uri, &partial, "param"));
    assert_hover_contains(server.output(), 8, "---@param");

    server.send(did_change(&main_uri, edited, 4));
    server.send(definition_request_at(
        9,
        &main_uri,
        edited_fixture.position("param_boss"),
    ));
    assert_definition_text(server.output(), 9, &type_uri, types, "Boss");

    let edited_types = types.replace("---@class Boss", "---@class Rival");
    server.send(did_open(&type_uri, &edited_types));
    server.send(definition_request_at(
        10,
        &main_uri,
        edited_fixture.position("param_boss"),
    ));
    assert!(response_with_id(server.output(), 10)["result"].is_null());
}

#[test]
fn deep_named_type_reexports_agree_across_editor_surfaces() {
    const DEPTHS: [usize; 5] = [1, 16, 64, 65, 256];
    let mut fixture_source = String::from(
        "-- file: tua.toml\nlanguage = \"luau\"\nsource = \"src\"\n-- file: src/main.tua\n",
    );

    for depth in DEPTHS {
        writeln!(
            fixture_source,
            "local Types{depth} = require(\"./chain_{depth:03}/layer_000\")"
        )
        .unwrap();
        writeln!(
            fixture_source,
            "local player_{depth}: Types{depth}.<|type_ref_{depth}|>Player{depth} = {{ health = {depth}, name = \"player\" }}"
        )
        .unwrap();
        writeln!(
            fixture_source,
            "local selected_{depth} = player_{depth}.health"
        )
        .unwrap();
        writeln!(fixture_source, "local copied_{depth} = player_{depth}").unwrap();
    }

    for depth in DEPTHS {
        for layer in 0..depth {
            let target = if layer + 1 == depth {
                "./leaf".to_owned()
            } else {
                format!("./layer_{:03}", layer + 1)
            };
            writeln!(
                fixture_source,
                "-- file: src/chain_{depth:03}/layer_{layer:03}.luau"
            )
            .unwrap();
            writeln!(
                fixture_source,
                "local Next = require(\"{target}\")\nexport type Player{depth} = Next.Player{depth}\nreturn {{}}"
            )
            .unwrap();
        }
        writeln!(fixture_source, "-- file: src/chain_{depth:03}/leaf.luau").unwrap();
        writeln!(
            fixture_source,
            "export type Player{depth} = {{ health: number, name: string }}\nreturn {{}}"
        )
        .unwrap();
    }

    let fixture = Fixture::parse(&fixture_source);
    let temp = fixture
        .write_to_temp("deep-named-type-reexports-lsp-surfaces")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let main_uri = path_uri(&temp.join("src/main.tua"));
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(
        1,
        path_uri(temp.path()),
        false,
    ));
    server.send(did_open(&main_uri, main));

    for (index, depth) in DEPTHS.into_iter().enumerate() {
        let first_id = 2 + index as u64 * 4;
        server.send(hover_request(
            first_id,
            &main_uri,
            main,
            &format!("player_{depth}\n"),
        ));
        server.send(hover_request(
            first_id + 1,
            &main_uri,
            main,
            &format!("selected_{depth} ="),
        ));
        server.send(completion_request(
            first_id + 2,
            &main_uri,
            main,
            &format!("player_{depth}."),
        ));
        server.send(type_definition_request_at(
            first_id + 3,
            &main_uri,
            fixture.position(&format!("type_ref_{depth}")),
        ));

        let output = server.output();
        assert_hover_contains(output, first_id, &format!("player_{depth}: Player{depth}"));
        assert_hover_contains(output, first_id + 1, &format!("selected_{depth}: number"));
        assert_completion_labels(output, first_id + 2, ["health", "name"]);

        let leaf = fixture.source(format!("src/chain_{depth:03}/leaf.luau"));
        let leaf_uri = path_uri(&temp.join(format!("src/chain_{depth:03}/leaf.luau")));
        assert_definition_text(
            output,
            first_id + 3,
            &leaf_uri,
            leaf,
            &format!("Player{depth}"),
        );
    }
    let diagnostic_id = 2 + DEPTHS.len() as u64 * 4;
    server.send(text_document_diagnostic_request(diagnostic_id, &main_uri));
    assert!(document_diagnostic_items(server.output(), diagnostic_id).is_empty());
}

#[test]
fn implementation_returns_functions_methods_exports_and_empty_for_dynamic_cases() {
    let fixture = Fixture::parse(
        r#"-- file: tua.toml
language = "luau"
source = "src"
-- file: src/main.tua
local Functions = require("functions")

type AccountState = { balance: number }
local Account = {}
Account.__index = Account

local function damage(player: AccountState)
  return player.balance
end

function Account:deposit(amount: number)
  return amount + 1
end

local account = setmetatable({ balance = 1 }, Account)
<|local_call|>damage(account)
account:<|method_call|>deposit(1)
Functions.<|module_call|>makePlayer()

local payload: unknown = {}
if type(payload) == "table" then
  payload.<|any_call|>missing()
end

local runtime = setmetatable({}, {
  __index = function()
    return function() end
  end,
})
runtime:<|meta_call|>onlyRuntime()

function run() end
function run() end
<|global_call|>run()
-- file: src/functions.luau
local function makePlayer()
  return {}
end

return {
  makePlayer = makePlayer,
}

"#,
    );
    let temp = fixture
        .write_to_temp("implementation-lsp")
        .expect("fixture should write");
    let main = fixture.source("src/main.tua");
    let functions = fixture.source("src/functions.luau");
    let main_uri = path_uri(&temp.join("src/main.tua"));
    let functions_uri = path_uri(&temp.join("src/functions.luau"));
    let output = run_messages(vec![
        initialize_with_root(1, path_uri(temp.path())),
        did_open(&main_uri, main),
        implementation_request_at(2, &main_uri, fixture.position("local_call")),
        implementation_request_at(3, &main_uri, fixture.position("method_call")),
        implementation_request_at(4, &main_uri, fixture.position("module_call")),
        implementation_request_at(5, &main_uri, fixture.position("any_call")),
        implementation_request_at(6, &main_uri, fixture.position("meta_call")),
        implementation_request_at(7, &main_uri, fixture.position("global_call")),
    ]);

    assert_first_location_text(&output, 2, &main_uri, main, "damage");
    assert_first_location_text(&output, 3, &main_uri, main, "deposit");
    assert_first_location_text(&output, 4, &functions_uri, functions, "makePlayer");
    assert_empty_locations(&output, 5);
    assert_empty_locations(&output, 6);
    assert_empty_locations(&output, 7);
}

#[test]
fn structural_method_navigation_crosses_type_imports() {
    let temp = TempProject::new("structural-method-navigation");
    let contracts = r#"export type Updatable = {
  --- advances the actor by one frame
  ---@param dt elapsed seconds
  update: (self: Updatable, dt: number) -> (),
}
return {}
"#;
    let actors = r#"local contracts = require("./contracts")
local particle: contracts.Updatable = {
  update = function(_, dt)
    print(math.sin(dt))
  end,
}
local unrelated = {
  update = function(_, dt)
    print(math.sin(dt))
  end,
}
return particle, unrelated
"#;
    let clocks = r#"local contracts = require("./contracts")
local clock: contracts.Updatable = {
  ["update"] = function(_, dt)
    print(math.cos(dt))
  end,
}
return clock
"#;
    let main = r#"local contracts = require("./contracts")
local function tick(value: contracts.Updatable, dt: number)
  value:update(dt)
end
return tick
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/contracts.tua", contracts);
    temp.write("src/actors.luau", actors);
    temp.write("src/clocks.tua", clocks);
    temp.write("src/main.tua", main);
    let main_uri = temp.uri_for("src/main.tua");
    let contracts_uri = temp.uri_for("src/contracts.tua");
    let actors_uri = temp.uri_for("src/actors.luau");
    let clocks_uri = temp.uri_for("src/clocks.tua");
    let method_position = lsp_position_with_offset(main, "value:update", "value:".len());
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&main_uri, main),
        did_open(&contracts_uri, contracts),
        definition_request(2, &main_uri, main, "value:update", "value:".len()),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "textDocument/implementation",
            "params": {
                "textDocument": { "uri": main_uri },
                "position": method_position
            }
        }),
        definition_request(
            4,
            &main_uri,
            main,
            "value: contracts.Updatable",
            "value: contracts.".len(),
        ),
        references_request(5, &contracts_uri, contracts, "update", 2, true),
        rename_request(6, &contracts_uri, contracts, "update", 2, "step"),
        did_open(&actors_uri, actors),
        rename_request(7, &actors_uri, actors, "update =", 0, "step"),
        hover_request(8, &main_uri, main, "update(dt)"),
    ]);

    assert_definition_text(&output, 2, &contracts_uri, contracts, "update");
    let implementations = response_with_id(&output, 3)["result"]
        .as_array()
        .expect("implementation result should be an array");
    assert_eq!(implementations.len(), 2, "{implementations:#?}");
    for (location, uri, source) in [
        (&implementations[0], &actors_uri, actors),
        (&implementations[1], &clocks_uri, clocks),
    ] {
        assert_eq!(&location["uri"], uri);
        assert_eq!(range_text(source, &location["range"]), "update");
        assert_eq!(location["range"]["start"]["line"], 2);
    }
    assert_hover_contains(&output, 8, "advances the actor by one frame");
    assert_hover_contains(&output, 8, "elapsed seconds");
    assert_definition_text(&output, 4, &contracts_uri, contracts, "Updatable");

    let references = response_with_id(&output, 5)["result"]
        .as_array()
        .expect("method references should be an array");
    assert_eq!(references.len(), 4, "{references:#?}");
    assert!(references
        .iter()
        .any(|reference| reference["uri"] == contracts_uri));
    assert!(references
        .iter()
        .any(|reference| reference["uri"] == actors_uri));
    assert!(references
        .iter()
        .any(|reference| reference["uri"] == clocks_uri));
    assert!(references
        .iter()
        .any(|reference| reference["uri"] == main_uri));

    for id in [6, 7] {
        let changes = response_with_id(&output, id)["result"]["changes"]
            .as_object()
            .expect("method rename should return workspace edits");
        let edits = changes
            .values()
            .filter_map(Value::as_array)
            .flatten()
            .collect::<Vec<_>>();
        assert_eq!(edits.len(), 4, "rename request {id}: {changes:#?}");
        assert!(edits.iter().all(|edit| edit["newText"] == "step"));
    }
}

#[test]
fn structural_method_completion_hover_and_signature_cross_type_imports() {
    let temp = TempProject::new("structural-method-editor-surfaces");
    let contracts = r#"export type Updatable = {
  --- advances the actor by one frame
  ---@param dt elapsed seconds
  update: (self: Updatable, dt: number) -> (),
}
return {}
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/contracts.luau", contracts);
    let main_uri = temp.uri_for("src/main.tua");
    let valid = r#"local contracts = require("./contracts")
local function tick(value: contracts.Updatable, dt: number)
  value:update(dt)
end
return tick
"#;
    let incomplete = valid.replace("value:update(dt)", "value:up");
    let signature = valid.replace("value:update(dt)", "value:update(");
    temp.write("src/main.tua", valid);
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&main_uri, valid));

    server.send(completion_request(2, &main_uri, valid, "value:up"));
    server.send(hover_request(3, &main_uri, valid, "update(dt)"));
    server.send(did_change(&main_uri, &incomplete, 2));
    server.send(completion_request(4, &main_uri, &incomplete, "value:up"));
    server.send(did_change(&main_uri, &signature, 3));
    server.send(signature_help_request(
        5,
        &main_uri,
        &signature,
        "value:update(",
    ));

    assert_completion_labels(server.output(), 2, ["update"]);
    assert_completion_labels(server.output(), 4, ["update"]);
    assert_hover_contains(server.output(), 3, "update: (Updatable, number) -> ()");
    assert_hover_contains(server.output(), 3, "advances the actor by one frame");
    assert_hover_contains(server.output(), 3, "elapsed seconds");
    assert_signature_label(server.output(), 5, "(dt: number) -> ()");
}

#[test]
fn call_hierarchy_returns_same_file_and_cross_file_callers() {
    let temp = TempProject::new("call-hierarchy-modules");
    let player = r#"type Player = { name: string }

local function makePlayer(name: string): Player
  return { name = name }
end

local function localCaller()
  return makePlayer("local")
end

return {
  makePlayer = makePlayer,
}
"#;
    let main = r#"local Player = require("player")

local function spawn()
  return Player.makePlayer("Ada")
end
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/player.tua", player);
    temp.write("src/main.tua", main);

    let player_uri = temp.uri_for("src/player.tua");
    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&player_uri, player));
    server.send(did_open(&main_uri, main));
    server.send(prepare_call_hierarchy_request(
        2,
        &player_uri,
        player,
        "makePlayer(name",
        0,
    ));

    let item = first_call_hierarchy_item(server.output(), 2);

    assert_eq!(item["name"], "makePlayer");
    assert_eq!(item["kind"], 12);
    assert_eq!(item["uri"], player_uri);
    assert_eq!(range_text(player, &item["selectionRange"]), "makePlayer");

    server.send(call_hierarchy_incoming_request(3, item.clone()));

    let incoming = response_with_id(server.output(), 3)["result"]
        .as_array()
        .expect("incoming calls should be an array");

    assert_eq!(
        call_hierarchy_from_names(incoming),
        vec!["spawn", "localCaller"]
    );
    assert_call_hierarchy_range_text(incoming, "spawn", main, "makePlayer");
    assert_call_hierarchy_range_text(incoming, "localCaller", player, "makePlayer");

    server.send(prepare_call_hierarchy_request(
        4, &main_uri, main, "spawn()", 0,
    ));
    let spawn = first_call_hierarchy_item(server.output(), 4);

    server.send(call_hierarchy_outgoing_request(5, spawn));

    let outgoing = response_with_id(server.output(), 5)["result"]
        .as_array()
        .expect("outgoing calls should be an array");

    assert_eq!(call_hierarchy_to_names(outgoing), vec!["makePlayer"]);
    assert_call_hierarchy_outgoing_range_text(outgoing, "makePlayer", main, "makePlayer");
}
#[test]
fn call_hierarchy_resolves_known_receiver_methods_and_ignores_any() {
    let uri = test_file_uri!("call-hierarchy-method.luau");
    let source = r#"--!strict
local Player = {}

function Player:heal(): number
    return 7
end

local function healPlayer(player: typeof(Player), payload: any): number
    payload:heal()
    return player:heal()
end
"#;
    let mut server = TestServer::new();

    server.send(did_open(uri, source));
    server.send(prepare_call_hierarchy_request(2, uri, source, "heal()", 0));

    let method = first_call_hierarchy_item(server.output(), 2);

    assert_eq!(method["name"], "Player:heal");
    assert_eq!(method["kind"], 6);

    server.send(call_hierarchy_incoming_request(3, method.clone()));

    let incoming = response_with_id(server.output(), 3)["result"]
        .as_array()
        .expect("incoming calls should be an array");

    assert_eq!(call_hierarchy_from_names(incoming), vec!["healPlayer"]);
    assert_call_hierarchy_range_text(incoming, "healPlayer", source, "heal");

    server.send(prepare_call_hierarchy_request(
        4,
        uri,
        source,
        "healPlayer(player",
        0,
    ));
    let caller = first_call_hierarchy_item(server.output(), 4);

    server.send(call_hierarchy_outgoing_request(5, caller));

    let outgoing = response_with_id(server.output(), 5)["result"]
        .as_array()
        .expect("outgoing calls should be an array");

    assert_eq!(call_hierarchy_to_names(outgoing), vec!["Player:heal"]);
    assert_call_hierarchy_outgoing_range_text(outgoing, "Player:heal", source, "heal");

    server.send(did_close(uri));
    server.send(call_hierarchy_incoming_request(6, method));
    let stale = response_with_id(server.output(), 6);
    assert_eq!(stale["error"]["code"], -32801, "{stale}");
}
#[test]
fn call_hierarchy_unknown_symbol_returns_empty_array() {
    let uri = test_file_uri!("missing-call-hierarchy.luau");
    let source = "missing()\n";
    let output = run_messages(vec![
        did_open(uri, source),
        prepare_call_hierarchy_request(2, uri, source, "missing", 0),
    ]);

    assert_eq!(response_with_id(&output, 2)["result"], json!([]));
}
#[test]
fn document_link_returns_resolved_require_targets() {
    let temp = TempProject::new("document-links");
    let main = r#"local Player = require("player")
local Legacy = require("legacy")
local Missing = require("missing")
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", main);
    temp.write("src/player.tua", "return {}\n");
    temp.write("src/legacy.lua", "return {}\n");

    let main_uri = temp.uri_for("src/main.tua");
    let player_uri = temp.uri_for("src/player.tua");
    let legacy_uri = temp.uri_for("src/legacy.lua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&main_uri, main),
        document_link_request(2, &main_uri),
    ]);
    let response = response_with_id(&output, 2);
    let links = response["result"]
        .as_array()
        .expect("document links should be an array");

    assert_eq!(links.len(), 2);
    assert_eq!(links[0]["target"], player_uri);
    assert_eq!(range_text(main, &links[0]["range"]), "player");
    assert_eq!(links[1]["target"], legacy_uri);
    assert_eq!(range_text(main, &links[1]["range"]), "legacy");
}
#[test]
fn will_rename_files_updates_same_folder_require() {
    let temp = TempProject::new("file-rename-require");
    let main = r#"local Player = require("player")
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", main);
    temp.write("src/player.tua", "return {}\n");

    let main_uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        will_rename_files_request(
            2,
            [(
                temp.uri_for("src/player.tua"),
                temp.uri_for("src/actor.tua"),
            )],
        ),
    ]);
    let edits = workspace_edit_changes_for_uri(&output, 2, &main_uri);

    assert_eq!(edits.len(), 1);
    assert_eq!(range_text(main, &edits[0]["range"]), "player");
    assert_eq!(edits[0]["newText"], "actor");
}

// Renames a typed resource file and returns the edits for `src/main.tua`.
fn typed_resource_rename_edits(
    name: &str,
    main: &str,
    files: &[&str],
    from: &str,
    to: &str,
) -> Vec<Value> {
    let temp = TempProject::new(name);
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    temp.write("src/main.tua", main);
    for file in files {
        temp.write(&format!("src/{file}"), "");
    }
    let main_uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        will_rename_files_request(
            2,
            [(
                temp.uri_for(&format!("src/{from}")),
                temp.uri_for(&format!("src/{to}")),
            )],
        ),
    ]);
    assert!(
        response_with_id(&output, 2)["error"].is_null(),
        "{:?}",
        response_with_id(&output, 2)
    );
    workspace_edit_changes_for_uri_optional(&output, 2, &main_uri)
        .map(<[Value]>::to_vec)
        .unwrap_or_default()
}

#[test]
fn will_rename_files_updates_typed_resource_members() {
    let main = r#"local assets = Assets.new("assets")
local player: Image = assets.sprites.player
local other: Image = assets["same.png"]
return player, other
"#;
    let files = [
        "assets/sprites/player.png",
        "assets/same.png",
        "assets/same.jpg",
    ];

    // A rename within a folder changes the member key.
    let edits = typed_resource_rename_edits(
        "rename-resource-member",
        main,
        &files,
        "assets/sprites/player.png",
        "assets/sprites/hero.png",
    );
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(range_text(main, &edits[0]["range"]), "player");
    assert_eq!(edits[0]["newText"], "hero");

    // A key that is not an identifier needs bracket access.
    let edits = typed_resource_rename_edits(
        "rename-resource-bracket",
        main,
        &files,
        "assets/sprites/player.png",
        "assets/sprites/hero-one.png",
    );
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(range_text(main, &edits[0]["range"]), ".player");
    assert_eq!(edits[0]["newText"], "[\"hero-one\"]");

    // Renaming one file can change another's key: `same.png` no longer
    // shares its stem, so its read becomes `same`.
    let edits = typed_resource_rename_edits(
        "rename-resource-neighbour",
        main,
        &files,
        "assets/same.jpg",
        "assets/other.jpg",
    );
    assert_eq!(edits.len(), 1, "{edits:?}");
    assert_eq!(range_text(main, &edits[0]["range"]), "\"same.png\"");
    assert_eq!(edits[0]["newText"], "\"same\"");

    // A move to another folder changes the member chain; the type checker
    // reports the read instead of an edit guessing at it.
    let edits = typed_resource_rename_edits(
        "rename-resource-move",
        main,
        &files,
        "assets/sprites/player.png",
        "assets/heroes/player.png",
    );
    assert!(edits.is_empty(), "{edits:?}");
}

#[test]
fn will_rename_files_updates_static_asset_references() {
    let temp = TempProject::new("file-rename-asset");
    let main = r#"local player = image("assets/player.png")
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = '.'\n");
    temp.write("main.tua", main);
    temp.write("assets/player.png", "");

    let main_uri = temp.uri_for("main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        will_rename_files_request(
            2,
            [(
                temp.uri_for("assets/player.png"),
                temp.uri_for("assets/hero.png"),
            )],
        ),
    ]);
    let edits = workspace_edit_changes_for_uri(&output, 2, &main_uri);

    assert_eq!(edits.len(), 1);
    assert_eq!(
        range_text(main, &edits[0]["range"]),
        "\"assets/player.png\""
    );
    assert_eq!(edits[0]["newText"], "\"assets/hero.png\"");
}
#[test]
fn will_rename_files_updates_a_relative_require_after_a_module_move() {
    let temp = TempProject::new("file-rename-import");
    let combat = r#"local Enemy = require("./enemy")
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/systems/combat.tua", combat);
    temp.write("src/systems/enemy.luau", "return {}\n");

    let combat_uri = temp.uri_for("src/systems/combat.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        will_rename_files_request(
            2,
            [(
                temp.uri_for("src/systems/enemy.luau"),
                temp.uri_for("src/entities/enemy.luau"),
            )],
        ),
    ]);
    let edits = workspace_edit_changes_for_uri(&output, 2, &combat_uri);

    assert_eq!(edits.len(), 1);
    assert_eq!(range_text(combat, &edits[0]["range"]), "./enemy");
    assert_eq!(edits[0]["newText"], "../entities/enemy");
}
#[test]
fn will_rename_files_preserves_configured_require_separator() {
    let temp = TempProject::new("file-rename-separator");
    let main = r#"local Player = require("entities/player")
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", main);
    temp.write("src/entities/player.tua", "return {}\n");

    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_change_configuration(json!({
        "requirePathSeparator": "/"
    })));
    server.send(will_rename_files_request(
        2,
        [(
            temp.uri_for("src/entities/player.tua"),
            temp.uri_for("src/actors/player.tua"),
        )],
    ));

    let edits = workspace_edit_changes_for_uri(server.output(), 2, &main_uri);

    assert_eq!(edits.len(), 1);
    assert_eq!(range_text(main, &edits[0]["range"]), "entities/player");
    assert_eq!(edits[0]["newText"], "actors/player");
}
#[test]
fn will_rename_files_skips_ignored_and_ambiguous_modules() {
    let ignored = TempProject::new("file-rename-ignored");
    let ignored_main = r#"local Player = require("generated.player")
"#;

    ignored.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    ignored.write("src/main.tua", ignored_main);
    ignored.write("src/generated/player.tua", "return {}\n");

    let mut server = TestServer::new();

    server.send(initialize_with_root(1, ignored.uri()));
    server.send(did_change_configuration(json!({
        "ignoredPaths": ["src/generated/**"]
    })));
    server.send(will_rename_files_request(
        2,
        [(
            ignored.uri_for("src/generated/player.tua"),
            ignored.uri_for("src/generated/actor.tua"),
        )],
    ));

    assert_eq!(response_with_id(server.output(), 2)["result"], Value::Null);

    let ambiguous = TempProject::new("file-rename-ambiguous");
    let ambiguous_main = r#"local Player = require("player")
local Helper = require("helper")
return Player, Helper
"#;

    ambiguous.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    ambiguous.write("src/main.tua", ambiguous_main);
    ambiguous.write("src/player.tua", "return {}\n");
    ambiguous.write("src/player.luau", "return {}\n");
    ambiguous.write("src/helper.luau", "return {}\n");
    ambiguous.write("src/taken.luau", "return {}\n");
    let player_move = (
        ambiguous.uri_for("src/player.tua"),
        ambiguous.uri_for("src/actor.tua"),
    );

    let output = run_messages(vec![
        initialize_with_root(1, ambiguous.uri()),
        will_rename_files_request(2, [player_move.clone()]),
        will_rename_files_request(
            3,
            [
                player_move,
                (
                    ambiguous.uri_for("src/helper.luau"),
                    ambiguous.uri_for("src/util.luau"),
                ),
            ],
        ),
        will_rename_files_request(
            4,
            [(
                ambiguous.uri_for("src/player.tua"),
                ambiguous.uri_for("src/taken.tua"),
            )],
        ),
    ]);

    assert_eq!(response_with_id(&output, 2)["result"], Value::Null);
    let edits = workspace_edit_changes_for_uri(&output, 3, &ambiguous.uri_for("src/main.tua"));
    assert_eq!(edits.len(), 1);
    assert_eq!(range_text(ambiguous_main, &edits[0]["range"]), "helper");
    assert_eq!(edits[0]["newText"], "util");
    assert_eq!(response_with_id(&output, 4)["error"]["code"], -32602);
}
#[test]
fn will_rename_files_skips_dynamic_module_specifiers() {
    let temp = TempProject::new("file-rename-dynamic");
    let main = r#"local moduleName = "player"
return require(moduleName)
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", main);
    temp.write("src/player.tua", "return {}\n");

    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        will_rename_files_request(
            2,
            [(
                temp.uri_for("src/player.tua"),
                temp.uri_for("src/actor.tua"),
            )],
        ),
    ]);

    assert_eq!(response_with_id(&output, 2)["result"], Value::Null);
}
#[test]
fn will_rename_files_only_edits_the_affected_workspace_root() {
    let game = TempProject::new("file-rename-game");
    let tools = TempProject::new("file-rename-tools");
    let main = r#"local Player = require("player")
"#;

    game.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    game.write("src/main.tua", main);
    game.write("src/player.tua", "return {}\n");
    tools.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    tools.write("src/main.tua", main);
    tools.write("src/player.tua", "return {}\n");

    let game_main_uri = game.uri_for("src/main.tua");
    let tools_main_uri = tools.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, game.uri()),
        workspace_folders_changed([tools.uri()], []),
        will_rename_files_request(
            2,
            [(
                game.uri_for("src/player.tua"),
                game.uri_for("src/actor.tua"),
            )],
        ),
    ]);

    let edits = workspace_edit_changes_for_uri(&output, 2, &game_main_uri);

    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0]["newText"], "actor");
    assert!(workspace_edit_changes_for_uri_optional(&output, 2, &tools_main_uri).is_none());
}
#[test]
fn document_highlight_returns_symbol_usages() {
    let uri = &standalone_navigation_uri("document-highlight");
    let source = r#"type Player = { hp: number }

local player: Player = { hp = 10 }

local function damage(target: Player, amount: number): Player
  target.hp -= amount
  return target
end

damage(player, 2)
player.hp = player.hp - 1
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        document_highlight_request(2, uri, source, "damage(player", "damage(".len()),
    ]);

    let highlights = response_with_id(&output, 2)["result"].as_array().unwrap();
    let ranges = highlights
        .iter()
        .map(|highlight| range_text(source, &highlight["range"]))
        .collect::<Vec<_>>();
    let kinds = highlights
        .iter()
        .map(|highlight| highlight["kind"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ranges, ["player", "player", "player", "player"]);
    assert_eq!(kinds, [3, 2, 2, 2]);
}
#[test]
fn document_highlight_unknown_document_returns_empty_array() {
    let uri = test_file_uri!("missing-document-highlight.tua");
    let output = run_messages(vec![document_highlight_request(2, uri, "", "", 0)]);
    let response = response_with_id(&output, 2);

    assert_eq!(response["result"], json!([]));
}
#[test]
fn definition_unknown_symbol_returns_null_result() {
    let uri = &standalone_navigation_uri("unknown-definition");
    let source = "local result = missing\n";
    let output = run_messages(vec![
        did_open(uri, source),
        definition_request(2, uri, source, "missing", 0),
    ]);

    let response = response_with_id(&output, 2);

    assert!(response["result"].is_null());
    assert!(response.get("error").is_none());
}
#[test]
fn references_returns_alias_function_local_and_table_field_locations() {
    let uri = &standalone_navigation_uri("references");
    let source = r#"type Vec2 = { x: number, y: number }
type Player = { pos: Vec2, hp: number, alive: boolean? }

local player: Player = {
  pos = { x = 0, y = 0 },
  hp = 10,
}

local function damage(target: Player, amount: number): Player
  target.hp -= amount
  return target
end

damage(player, 2)
player.hp = player.hp - 1

local payload: any = {}
local dynamic = payload.value
local unresolved = missing
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        references_request(2, uri, source, "player: Player", "player: ".len(), true),
        references_request(3, uri, source, "damage(player", 0, true),
        references_request(4, uri, source, "damage(player", "damage(".len(), true),
        references_request(5, uri, source, "target.hp", "target.".len(), true),
    ]);

    assert_reference_texts(&output, 2, source, ["Player", "Player", "Player", "Player"]);
    assert_reference_texts(&output, 3, source, ["damage", "damage"]);
    assert_reference_texts(&output, 4, source, ["player", "player", "player", "player"]);
    assert_reference_texts(&output, 5, source, ["hp", "hp", "hp", "hp", "hp"]);
    let locations = response_with_id(&output, 5)["result"].as_array().unwrap();
    assert!(locations.iter().any(|location| {
        location["range"]["start"] == lsp_position_with_offset(source, "hp: number", 0)
    }));
}
#[test]
fn references_returns_require_alias_usages() {
    let uri = &standalone_navigation_uri("require-alias-references");
    let source = r#"local Player = require("player")
Player.load()
Player.draw()
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        references_request(2, uri, source, "Player = require", 0, true),
        references_request(3, uri, source, "Player = require", 0, false),
    ]);

    assert_reference_texts(&output, 2, source, ["Player", "Player", "Player"]);
    assert_reference_texts(&output, 3, source, ["Player", "Player"]);
}
#[test]
fn references_can_exclude_declarations_and_returns_empty_for_unknowns() {
    let uri = &standalone_navigation_uri("quiet-references");
    let source = r#"type Player = { hp: number }
local player: Player = { hp = 10 }
player.hp = player.hp - 1

local payload: any = {}
local dynamic = payload.value
local unresolved = missing
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        references_request(2, uri, source, "player: Player", "player: ".len(), false),
        references_request(3, uri, source, "payload.value", "payload.".len(), true),
        references_request(4, uri, source, "missing", 0, true),
    ]);

    assert_reference_texts(&output, 2, source, ["Player"]);
    assert_reference_texts(&output, 3, source, []);
    assert_reference_texts(&output, 4, source, []);

    {
        let uri = &standalone_navigation_uri("ambiguous-property-references");
        let source = r#"type Ally = { kind: "ally", hp: number }
type Rival = { kind: "rival", hp: number }

local function health(actor: Ally | Rival)
  return actor.hp
end

return health
"#;
        let output = run_messages(vec![
            did_open(uri, source),
            references_request(2, uri, source, "actor.hp", "actor.".len(), true),
        ]);
        let response = response_with_id(&output, 2);
        assert_eq!(response["error"]["code"], -32803, "{response}");
        assert_eq!(
            response["error"]["message"],
            "Property has multiple or incomplete checked declarations"
        );
    }
}
#[test]
fn references_project_wide_include_exported_module_callers() {
    let temp = TempProject::new("project-references-export");
    let player = r#"type Player = { name: string }

local function makePlayer(name: string): Player
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;
    let main = r#"local Player = require("player")

local made = Player.makePlayer("Ada")
"#;
    let enemy = r#"local Player = require("player")

local enemy = Player.makePlayer("Bea")
"#;
    let outside = r#"local Player = require("player")

local skipped = Player.makePlayer("Outside")
"#;

    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    temp.write("src/player.tua", player);
    temp.write("src/main.tua", main);
    temp.write("src/enemy.tua", enemy);
    temp.write("scratch/outside.tua", outside);

    let player_uri = temp.uri_for("src/player.tua");
    let main_uri = temp.uri_for("src/main.tua");
    let enemy_uri = temp.uri_for("src/enemy.tua");
    let outside_uri = temp.uri_for("scratch/outside.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&player_uri, player),
        references_request(2, &player_uri, player, "makePlayer(name", 0, true),
        references_request(3, &player_uri, player, "makePlayer(name", 0, false),
    ]);

    assert_reference_texts_for_uri(
        &output,
        2,
        &player_uri,
        player,
        ["makePlayer", "makePlayer", "makePlayer"],
    );
    assert_reference_texts_for_uri(&output, 2, &main_uri, main, ["makePlayer"]);
    assert_reference_texts_for_uri(&output, 2, &enemy_uri, enemy, ["makePlayer"]);
    assert_reference_texts_for_uri(&output, 2, &outside_uri, outside, []);

    assert_reference_texts_for_uri(
        &output,
        3,
        &player_uri,
        player,
        ["makePlayer", "makePlayer"],
    );
    assert_reference_texts_for_uri(&output, 3, &main_uri, main, ["makePlayer"]);
    assert_reference_texts_for_uri(&output, 3, &enemy_uri, enemy, ["makePlayer"]);
}
#[test]
fn references_project_wide_update_after_watched_file_changes() {
    let temp = TempProject::new("project-references-watch");
    let player = r#"type Player = { name: string }

local function makePlayer(name: string): Player
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;
    let main_before = r#"local Player = require("./player")

local made = Player.makePlayer("Ada")
"#;
    let main_after = format!("{main_before}local other = Player.makePlayer(\"Bea\")\n");

    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    temp.write("src/player.luau", player);
    temp.write("src/main.tua", main_before);

    let player_uri = temp.uri_for("src/player.luau");
    let main_uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&player_uri, player));
    server.send(references_request(
        2,
        &player_uri,
        player,
        "makePlayer(name",
        0,
        false,
    ));
    assert_reference_texts_for_uri(server.output(), 2, &main_uri, main_before, ["makePlayer"]);

    temp.write("src/main.tua", &main_after);
    server.send(watched_files_changed([(&main_uri, 2)]));
    server.send(references_request(
        3,
        &player_uri,
        player,
        "makePlayer(name",
        0,
        false,
    ));

    assert_reference_texts_for_uri(
        server.output(),
        3,
        &main_uri,
        &main_after,
        ["makePlayer", "makePlayer"],
    );
}
#[test]
fn references_project_wide_include_loaded_globals_without_local_shadows() {
    let temp = TempProject::new("project-references-globals");
    let globals = r#"function greet(name: string): string
  return name
end

local own = greet("Local")
"#;
    let main = r#"require("./globals")
local message = greet("Ada")
"#;
    let shadow = r#"require("./globals")
local function greet()
  return "shadow"
end

local value = greet()
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/globals.luau", globals);
    temp.write("src/main.tua", main);
    temp.write("src/shadow.tua", shadow);
    let unloaded = "local message = greet(\"Ada\")\nreturn message\n";
    temp.write("src/unloaded.tua", unloaded);

    let globals_uri = temp.uri_for("src/globals.luau");
    let main_uri = temp.uri_for("src/main.tua");
    let shadow_uri = temp.uri_for("src/shadow.tua");
    let unloaded_uri = temp.uri_for("src/unloaded.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&globals_uri, globals),
        references_request(2, &globals_uri, globals, "greet(name", 0, true),
        references_request(3, &globals_uri, globals, "greet(name", 0, false),
        did_open(&main_uri, main),
        references_request(4, &main_uri, main, "greet(\"Ada\")", 0, false),
    ]);

    assert_reference_texts_for_uri(&output, 2, &globals_uri, globals, ["greet", "greet"]);
    assert_reference_texts_for_uri(&output, 2, &main_uri, main, ["greet"]);
    assert_reference_texts_for_uri(&output, 2, &shadow_uri, shadow, []);
    assert_reference_texts_for_uri(&output, 2, &unloaded_uri, unloaded, []);

    assert_reference_texts_for_uri(&output, 3, &globals_uri, globals, ["greet"]);
    assert_reference_texts_for_uri(&output, 3, &main_uri, main, ["greet"]);
    assert_reference_texts_for_uri(&output, 4, &globals_uri, globals, ["greet"]);
    assert_reference_texts_for_uri(&output, 4, &main_uri, main, ["greet"]);
    assert_reference_texts_for_uri(&output, 4, &shadow_uri, shadow, []);
}
#[test]
fn references_unknown_document_returns_empty_array() {
    let uri = test_file_uri!("missing-references.tua");
    let output = run_messages(vec![references_request(
        2,
        uri,
        "local value = missing\n",
        "missing",
        0,
        true,
    )]);
    let response = response_with_id(&output, 2);

    assert_eq!(response["result"], json!([]));
}
#[test]
fn prepare_rename_returns_alias_and_table_field_ranges_and_placeholders() {
    let uri = &standalone_navigation_uri("prepare-rename");
    let source = r#"type Player = { hp: number }
local player: Player = { hp = 10 }
player.hp = player.hp - 1
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        prepare_rename_request(2, uri, source, "player: Player", "player: ".len()),
        prepare_rename_request(3, uri, source, "player.hp", "player.".len()),
    ]);
    let supported = response_with_id(&output, 2);
    let field = response_with_id(&output, 3);

    assert_eq!(supported["result"]["placeholder"], "Player");
    assert_eq!(range_text(source, &supported["result"]["range"]), "Player");
    assert_eq!(field["result"]["placeholder"], "hp");
    assert_eq!(range_text(source, &field["result"]["range"]), "hp");
}
#[test]
fn rename_returns_workspace_edits_for_alias_function_local_and_parameter() {
    let uri = &standalone_navigation_uri("rename");
    let source = r#"type Vec2 = { x: number, y: number }
type Player = { pos: Vec2, hp: number, alive: boolean? }

local player: Player = {
  pos = { x = 0, y = 0 },
  hp = 10,
}

local function damage(target: Player, amount: number): Player
  target.hp -= amount
  return target
end

damage(player, 2)
player.hp = player.hp - 1
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        rename_request(2, uri, source, "player: Player", "player: ".len(), "Actor"),
        rename_request(3, uri, source, "damage(player", 0, "hurt"),
        rename_request(4, uri, source, "damage(player", "damage(".len(), "hero"),
        rename_request(5, uri, source, "return target", "return ".len(), "victim"),
    ]);

    assert_rename_edit_texts(
        &output,
        2,
        uri,
        source,
        ["Player", "Player", "Player", "Player"],
        "Actor",
    );
    assert_rename_edit_texts(&output, 3, uri, source, ["damage", "damage"], "hurt");
    assert_rename_edit_texts(
        &output,
        4,
        uri,
        source,
        ["player", "player", "player", "player"],
        "hero",
    );
    assert_rename_edit_texts(
        &output,
        5,
        uri,
        source,
        ["target", "target", "target"],
        "victim",
    );
}
#[test]
fn rename_project_wide_exported_function_from_caller() {
    let temp = TempProject::new("rename-exported-function");
    let player = r#"type Player = { name: string }

local function makePlayer(name: string): Player
  return { name = name }
end

return {
  makePlayer = makePlayer,
}
"#;
    let main = r#"local Player = require("player")

local made = Player.makePlayer("Ada")
"#;
    let enemy = r#"local Player = require("player")

local enemy = Player.makePlayer("Bea")
"#;

    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    temp.write("src/player.tua", player);
    temp.write("src/main.tua", main);
    temp.write("src/enemy.tua", enemy);

    let player_uri = temp.uri_for("src/player.tua");
    let main_uri = temp.uri_for("src/main.tua");
    let enemy_uri = temp.uri_for("src/enemy.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&main_uri, main),
        did_open(&player_uri, player),
        prepare_rename_request(2, &main_uri, main, "Player.makePlayer", "Player.".len()),
        rename_request(
            3,
            &main_uri,
            main,
            "Player.makePlayer",
            "Player.".len(),
            "createPlayer",
        ),
        rename_request(4, &player_uri, player, "makePlayer(name", 0, "createPlayer"),
    ]);
    let prepared = response_with_id(&output, 2);

    assert_eq!(range_text(main, &prepared["result"]["range"]), "makePlayer");
    assert_eq!(prepared["result"]["placeholder"], "makePlayer");
    assert_rename_edit_texts(
        &output,
        3,
        &player_uri,
        player,
        ["makePlayer"],
        "createPlayer",
    );
    assert_rename_edit_texts(&output, 3, &main_uri, main, ["makePlayer"], "createPlayer");
    assert_rename_edit_texts(
        &output,
        3,
        &enemy_uri,
        enemy,
        ["makePlayer"],
        "createPlayer",
    );
    let public_edit = &workspace_edit_changes_for_uri(&output, 3, &player_uri)[0];
    assert_eq!(
        public_edit["range"]["start"],
        lsp_position_of(player, "makePlayer =")
    );
    assert_rename_edit_texts(
        &output,
        4,
        &player_uri,
        player,
        ["makePlayer", "makePlayer"],
        "createPlayer",
    );
    assert!(workspace_edit_changes_for_uri_optional(&output, 4, &main_uri).is_none());
    assert!(workspace_edit_changes_for_uri_optional(&output, 4, &enemy_uri).is_none());
}
#[test]
fn rename_project_wide_type_alias_references() {
    let temp = TempProject::new("rename-type-alias");
    let types = r#"export type Player = { hp: number }

local localPlayer: Player = { hp = 10 }
return { localPlayer = localPlayer }
"#;
    let main = r#"local Types = require("types")
local player: Types.Player = { hp = 10 }
"#;
    let enemy = r#"local Types = require("types")
local enemy: Types.Player? = nil
"#;

    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    temp.write("src/types.tua", types);
    temp.write("src/main.tua", main);
    temp.write("src/enemy.tua", enemy);

    let types_uri = temp.uri_for("src/types.tua");
    let main_uri = temp.uri_for("src/main.tua");
    let enemy_uri = temp.uri_for("src/enemy.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&types_uri, types),
        rename_request(2, &types_uri, types, "type Player", "type ".len(), "Actor"),
    ]);

    assert_rename_edit_texts(&output, 2, &types_uri, types, ["Player", "Player"], "Actor");
    assert_rename_edit_texts(&output, 2, &main_uri, main, ["Player"], "Actor");
    assert_rename_edit_texts(&output, 2, &enemy_uri, enemy, ["Player"], "Actor");
}
#[test]
fn rename_supports_table_fields_and_rejects_unknowns_and_invalid_names() {
    let uri = &standalone_navigation_uri("quiet-rename");
    let source = r#"type Player = { hp: number }
local player: Player = { hp = 10 }
player.hp = player.hp - 1
local unresolved = missing
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        rename_request(2, uri, source, "player.hp", "player.".len(), "health"),
        rename_request(3, uri, source, "missing", 0, "known"),
        rename_request(
            4,
            uri,
            source,
            "player: Player",
            "player: ".len(),
            "not-valid",
        ),
        rename_request(5, uri, source, "player: Player", "player: ".len(), "while"),
    ]);

    assert_rename_edit_texts(&output, 2, uri, source, ["hp", "hp", "hp", "hp"], "health");
    let edits = workspace_edit_changes_for_uri(&output, 2, uri);
    assert!(edits
        .iter()
        .any(|edit| edit["range"]["start"] == lsp_position_of(source, "hp = 10")));
    for (id, reason) in [
        (
            3,
            "This symbol has no qualified lexical local/import namespace identity",
        ),
        (4, "Invalid Luau replacement identifier"),
        (5, "Invalid Luau replacement identifier"),
    ] {
        let response = response_with_id(&output, id);
        assert_eq!(response["error"]["code"], -32803, "{response}");
        assert_eq!(response["error"]["message"], reason);
        assert!(response.get("result").is_none());
    }
}
#[test]
fn rename_returns_null_for_ambiguous_project_globals() {
    let temp = TempProject::new("rename-ambiguous-globals");
    let first = r#"function greet(name: string): string
  return name
end
"#;
    let second = r#"function greet()
  return "shadow"
end
"#;

    temp.write("tua.toml", "source = \"src\"\n");
    temp.write("src/first.tua", first);
    temp.write("src/second.tua", second);

    let first_uri = temp.uri_for("src/first.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&first_uri, first),
        rename_request(2, &first_uri, first, "greet(name", 0, "salute"),
    ]);

    assert!(response_with_id(&output, 2)["result"].is_null());
}
#[test]
fn rename_unknown_document_returns_null() {
    let uri = test_file_uri!("missing-rename.tua");
    let output = run_messages(vec![rename_request(
        2,
        uri,
        "local value = missing\n",
        "missing",
        0,
        "known",
    )]);
    let response = response_with_id(&output, 2);

    assert!(response["result"].is_null());
}

#[test]
fn definition_resolves_inferred_imported_record_array_receivers() {
    let temp = TempProject::new("gameplay-record-array-navigation");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let actors = r#"local function new()
  local actor = {}

  function actor.damage(amount: number)
    return amount > 100
  end

  return actor
end

return { new = new }
"#;
    let main = r#"local Actors = require("./actors")
local actors = { Actors.new() }
local target = actors[1]
target.damage(1)
for _, actor in ipairs(actors) do
  actor.damage(2)
end
"#;
    temp.write("src/actors.luau", actors);
    temp.write("src/main.tua", main);
    let actors_uri = temp.uri_for("src/actors.luau");
    let main_uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&main_uri, main),
        definition_request(2, &main_uri, main, "target.damage", "target.".len()),
        definition_request(3, &main_uri, main, "actor.damage", "actor.".len()),
    ]);
    assert_definition_text(&output, 2, &actors_uri, actors, "damage");
    assert_definition_text(&output, 3, &actors_uri, actors, "damage");
}
