use super::*;

#[test]
fn side_effect_imported_global_hover_follows_unique_runtime_definition() {
    let temp = TempProject::new("side-effect-global-hover");
    let main = "require('bridge')\nlocal ready = loadAssets()\nreturn ready\n";
    let bridge = "return require('globals')\n";
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write("src/main.tua", main);
    temp.write("src/bridge.tua", bridge);
    temp.write(
        "src/globals.tua",
        "--- Loads the game assets.\nfunction loadAssets()\n  return true\nend\nreturn {}\n",
    );
    temp.write(
        "src/other.tua",
        "function loadAssets()\n  return false\nend\n",
    );
    let uri = temp.uri_for("src/main.tua");
    let bridge_uri = temp.uri_for("src/bridge.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, main));
    server.send(hover_request(2, &uri, main, "loadAssets()"));
    assert_hover_contains(server.output(), 2, "loadAssets");
    assert_hover_contains(server.output(), 2, "Loads the game assets.");
    server.send(hover_request(5, &uri, main, "ready\n"));
    assert_hover_contains(server.output(), 5, "ready: boolean");

    let early = "local ready = loadAssets()\nrequire('bridge')\nreturn ready\n";
    server.send(did_change(&uri, early, 2));
    server.send(hover_request(6, &uri, early, "loadAssets()"));
    assert!(response_with_id(server.output(), 6)["result"].is_null());

    let replaced_loader = format!("package.loaded.globals = {{}}\n{main}");
    server.send(did_change(&uri, &replaced_loader, 3));
    server.send(hover_request(7, &uri, &replaced_loader, "loadAssets()"));
    assert!(response_with_id(server.output(), 7)["result"].is_null());
    server.send(did_change(&uri, main, 4));

    server.send(did_open(&bridge_uri, bridge));
    server.send(did_change(
        &bridge_uri,
        "require('globals')\nrequire('other')\n",
        2,
    ));
    server.send(hover_request(3, &uri, main, "loadAssets()"));
    assert!(response_with_id(server.output(), 3)["result"].is_null());
    server.send(did_change(&bridge_uri, bridge, 3));
    server.send(hover_request(4, &uri, main, "loadAssets()"));
    assert_hover_contains(server.output(), 4, "Loads the game assets.");
}

#[test]
fn side_effect_imported_global_hover_stops_after_consumer_assignment() {
    let temp = TempProject::new("side-effect-global-override");
    let main = "require('bridge')\nlocal result = loadAssets()\n";
    let overridden = "require('bridge')\nloadAssets = function() return false end\nlocal result = loadAssets()\n";
    let global_table_override =
        "require('bridge')\n_G.loadAssets = function() return false end\nlocal result = loadAssets()\n";
    let own_function =
        "require('bridge')\nfunction loadAssets() return false end\nlocal result = loadAssets()\n";
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'lua51'\n",
    );
    temp.write("src/main.tua", main);
    temp.write("src/bridge.tua", "require('globals')\n");
    temp.write(
        "src/globals.tua",
        "--- Loads assets.\nfunction loadAssets()\n  return true\nend\n",
    );
    let uri = temp.uri_for("src/main.tua");
    let globals_uri = temp.uri_for("src/globals.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, main));
    server.send(hover_request(2, &uri, main, "loadAssets()"));
    assert_hover_contains(server.output(), 2, "Loads assets.");
    server.send(definition_request(
        3,
        &uri,
        main,
        "result = loadAssets()",
        "result = ".len(),
    ));
    assert_eq!(
        response_with_id(server.output(), 3)["result"]["uri"],
        globals_uri
    );

    server.send(did_change(&uri, overridden, 2));
    server.send(hover_request(4, &uri, overridden, "loadAssets()"));
    let hover = response_with_id(server.output(), 4)["result"]["contents"]["value"]
        .as_str()
        .unwrap_or("");
    assert!(
        !hover.contains("Loads assets."),
        "overridden global must not inherit imported docs: {hover}"
    );
    server.send(definition_request(
        5,
        &uri,
        overridden,
        "result = loadAssets()",
        "result = ".len(),
    ));
    let replaced = &response_with_id(server.output(), 5)["result"];
    assert_eq!(replaced["uri"], uri);
    assert_eq!(
        replaced["range"]["start"],
        json!({ "line": 1, "character": 13 })
    );

    server.send(did_change(&uri, global_table_override, 3));
    server.send(hover_request(
        8,
        &uri,
        global_table_override,
        "loadAssets()",
    ));
    let hover = response_with_id(server.output(), 8)["result"]["contents"]["value"]
        .as_str()
        .unwrap_or("");
    assert!(
        !hover.contains("Loads assets."),
        "_G override must not inherit imported docs: {hover}"
    );
    server.send(definition_request(
        9,
        &uri,
        global_table_override,
        "result = loadAssets()",
        "result = ".len(),
    ));
    assert!(response_with_id(server.output(), 9)["result"].is_null());

    server.send(did_change(&uri, own_function, 4));
    server.send(definition_request(
        6,
        &uri,
        own_function,
        "result = loadAssets()",
        "result = ".len(),
    ));
    assert_eq!(response_with_id(server.output(), 6)["result"]["uri"], uri);

    server.send(did_change(&uri, main, 5));
    server.send(hover_request(7, &uri, main, "loadAssets()"));
    assert_hover_contains(server.output(), 7, "Loads assets.");

    let bridge_uri = temp.uri_for("src/bridge.tua");
    server.send(did_open(&bridge_uri, "require('globals')\n"));
    server.send(did_change(
        &bridge_uri,
        "require('globals')\nloadAssets = function() return false end\n",
        2,
    ));
    server.send(hover_request(10, &uri, main, "loadAssets()"));
    let hover = response_with_id(server.output(), 10)["result"]["contents"]["value"]
        .as_str()
        .unwrap_or("");
    assert!(
        !hover.contains("Loads assets."),
        "bridge override must not inherit imported docs: {hover}"
    );
    server.send(definition_request(
        11,
        &uri,
        main,
        "result = loadAssets()",
        "result = ".len(),
    ));
    assert!(response_with_id(server.output(), 11)["result"].is_null());
    server.send(did_change(&bridge_uri, "require('globals')\n", 3));
    server.send(hover_request(12, &uri, main, "loadAssets()"));
    assert_hover_contains(server.output(), 12, "Loads assets.");

    let mixed = r#"require('bridge')
local before = loadAssets()
loadAssets = function()
  return 'local'
end
local after = loadAssets()
return before, after
"#;
    server.send(did_change(&uri, mixed, 6));
    server.send(hover_request(13, &uri, mixed, "before, after"));
    assert_hover_contains(server.output(), 13, "before: boolean");
    server.send(hover_request(14, &uri, mixed, "after\n"));
    assert_hover_contains(server.output(), 14, "after: string");
    server.send(hover_request(15, &uri, mixed, "loadAssets()"));
    assert_hover_contains(server.output(), 15, "Loads assets.");
    server.send(definition_request(
        16,
        &uri,
        mixed,
        "after = loadAssets()",
        "after = ".len(),
    ));
    let replaced = &response_with_id(server.output(), 16)["result"];
    assert_eq!(replaced["uri"], uri);
    assert_eq!(
        replaced["range"]["start"],
        json!({ "line": 2, "character": 13 })
    );
}

#[test]
fn hover_returns_known_alias_local_function_and_table_field_types() {
    let uri = test_file_uri!("hover.luau");
    let source = r#"type Vec2 = { x: number, y: number }
type Player = { pos: Vec2, hp: number }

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
        hover_request(2, uri, source, "Vec2"),
        hover_request(3, uri, source, "player:"),
        hover_request(4, uri, source, "damage(player"),
        hover_request(5, uri, source, "hp = player"),
        hover_request(6, uri, source, "target.hp"),
    ]);

    assert_hover_contains(&output, 2, "type Vec2 = { x: number, y: number }");
    assert_hover_contains(&output, 3, "player: Player");
    assert_hover_contains(&output, 4, "damage: (Player, number) -> Player");
    assert_hover_contains(&output, 5, "number");
    assert_hover_contains(&output, 6, "target: Player");
}

#[test]
fn hover_displays_generic_function_binders() {
    let uri = test_file_uri!("hover-generic-function.luau");
    let source = r#"local function identity<T>(value: T): T
  return value
end

identity("text")
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        hover_request(2, uri, source, "identity<T>"),
    ]);

    assert_hover_contains(&output, 2, "<T>(T) -> T");
}

#[test]
fn hover_preserves_pretty_printed_multiline_types_in_markdown() {
    let uri = test_file_uri!("pretty-hover.luau");
    let source = r#"type Feedback = {
  animation: string,
  callback: (event: string, previous: number, state: boolean) -> boolean,
  duration: number,
  event: string,
  payload: { channel: string, cue: string, volume: number },
  restart: boolean,
  target: string,
}
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        hover_request(2, uri, source, "Feedback"),
    ]);
    let contents = hover_contents(&output, 2);

    assert!(contents.starts_with("```luau\ntype Feedback = {\n"));
    assert!(contents.contains("\n  callback: "));
    assert!(contents.contains("\n  payload: "));
    assert!(contents.contains("\n}\n```"));
}

#[test]
fn hover_returns_inferred_function_return_type() {
    let uri = test_file_uri!("inferred-return-hover.luau");
    let source = r#"function test(a: boolean)
  return ""
end

test(false)
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        hover_request(2, uri, source, "test(a"),
        hover_request(3, uri, source, "test(false"),
    ]);

    assert_hover_contains(&output, 2, "(boolean) -> string");
    assert_hover_contains(&output, 3, "test: (boolean) -> string");
}

#[test]
fn hover_resolves_indexed_assignment_parts_without_comparison_fallbacks() {
    let uri = test_file_uri!("indexed-assignment-hover.luau");
    let source = r#"local actors: {number} = {}

actors[1] = 'a'
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        hover_request(2, uri, source, "actors[1]"),
        hover_request(3, uri, source, "1] ="),
        hover_request(4, uri, source, "'a'"),
        hover_request(5, uri, source, "= 'a'"),
    ]);

    assert_hover_contains(&output, 2, "actors: {number}");
    assert_hover_contains(&output, 3, "number");
    assert_hover_contains(&output, 4, "string");
    assert!(response_with_id(&output, 5)["result"].is_null());
}

#[test]
fn hover_renders_checked_types_and_current_authored_markdown() {
    let uri = test_file_uri!("documented-hover.luau");
    let source = r#"type Player = { hp: number }

--- Applies damage.
--- Returns the updated player.
local function damage(target: Player): Player
  return target
end

local apply = damage
apply({ hp = 10 })

do
  local function damage(target: Player): Player
    return target
  end

  damage({ hp = 3 })
end
"#;
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    server.send(hover_request(2, uri, source, "apply({"));
    server.send(hover_request(3, uri, source, "damage({ hp = 3"));

    let contents = hover_contents(server.output(), 2);
    assert!(contents.starts_with("```luau\napply: (Player) -> Player\n```"));
    assert!(contents.contains("Applies damage.\nReturns the updated player."));
    assert!(!hover_contents(server.output(), 3).contains("Applies damage."));

    let changed = source.replace("Applies damage.", "Resolves damage.");
    server.send(did_change(uri, &changed, 2));
    server.send(hover_request(4, uri, &changed, "apply({"));
    let contents = hover_contents(server.output(), 4);
    assert!(contents.contains("Resolves damage.\nReturns the updated player."));
    assert!(!contents.contains("Applies damage."));
}
#[test]
fn hover_unknown_symbol_returns_null_result() {
    let uri = test_file_uri!("unknown-hover.luau");
    let source = "local result = missing\n";
    let output = run_messages(vec![
        did_open(uri, source),
        hover_request(2, uri, source, "missing"),
    ]);

    let response = response_with_id(&output, 2);

    assert!(response["result"].is_null());
    assert!(response.get("error").is_none());
}
#[test]
fn hover_uses_current_file_fast_path_before_project_snapshot() {
    let temp = TempProject::new("hover-current-file-fast-path");
    let uri = temp.uri_for("src/main.tua");
    let source = "local outside_function = 1\nprint(outside_function)\n";
    let mut server = TestServer::new();

    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    temp.write("src/main.tua", source);
    for index in 0..12 {
        let path = format!("src/other_{index}.tua");
        let contents = format!("type Other{index} = {{ value: number }}\n");

        temp.write(&path, &contents);
    }
    server.send_without_drain(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(cache_stats_request(2));
    server.send_without_drain(hover_request(3, &uri, source, "outside_function"));
    server.send_without_drain(cache_stats_request(4));
    server.send_without_drain(hover_request(5, &uri, source, "outside_function"));
    server.send_without_drain(cache_stats_request(6));

    for id in [3, 5] {
        assert_hover_contains(server.output(), id, "outside_function: number");
    }

    let before = &response_with_id(server.output(), 2)["result"];
    let after = &response_with_id(server.output(), 6)["result"];
    assert_eq!(before["parse"], after["parse"]);
    assert_eq!(before["typeEnvironment"], after["typeEnvironment"]);

    let native_session = |id| {
        response_with_id(server.output(), id)["result"]["nativeLuau"]["sessions"]
            .as_object()
            .and_then(|sessions| sessions.values().next())
            .unwrap()
    };
    let cold = native_session(4);
    let warm = native_session(6);
    assert_eq!(
        cold["metrics"]["checkedModules"],
        json!([crate::server::uri::path_from_uri(&uri)])
    );
    assert_eq!(warm["metrics"]["checkedModules"], json!([]));
    assert_eq!(warm["usageFactsIncluded"], false);
}
#[test]
fn hover_returns_lua_and_love_items() {
    let project = TempProject::new("checked-love-hover");
    project.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\ntarget = \"love11-luajit\"\n",
    );
    let source = r#"local value = math.sin(1)
love.graphics.print("hi", 0, 0)
local draw = love.graphics.print
draw("alias", 0, 0)
local love = { graphics = { print = function(text: string) return text end } }
love.graphics.print("shadow")
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
        hover_request(2, &uri, source, "sin"),
        hover_request(3, &uri, source, "print(\"hi\""),
        hover_request(4, &uri, source, "draw(\"alias\""),
        hover_request(5, &uri, source, "print(\"shadow\""),
    ]);

    assert_hover_contains(&output, 2, "(number) -> number");
    for id in [3, 4] {
        assert_hover_contains(&output, id, "string, number?, number?");
        assert_hover_contains(&output, id, "Draws text on screen");
        assert_hover_contains(
            &output,
            id,
            "[Open LOVE wiki](https://love2d.org/wiki/love.graphics.print)",
        );
    }
    assert_hover_contains(&output, 5, "(string) -> string");
    assert!(!hover_contents(&output, 5).contains("Open LOVE wiki"));
}

#[test]
fn hover_returns_typed_signal_event_schema() {
    let temp = TempProject::new("adopted-signal-schema-hover");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = r#"local events = signal()
events:declare("player.hit", function(player: string, damage: number) end)
events:emit("player.hit", "Ada", 12)
"#;
    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        hover_request(2, &uri, source, "player.hit\", \"Ada\""),
    ]);
    let contents = hover_contents(&output, 2);
    let response = response_with_id(&output, 2);

    assert!(contents.contains("SignalBus event"));
    assert!(contents.contains("player: string, damage: number"));
    assert_eq!(
        range_text(source, &response["result"]["range"]),
        "player.hit"
    );
}
#[test]
fn hover_identifies_only_authored_requires_to_resolved_modules() {
    let project = TempProject::new("resolved-module-literal-hover");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/ship.luau", "return { speed = 8 }\n");
    let source = r#"local Ship = require("./ship")

do
  local function require(name: string): string
    return name
  end
  print(require("./ship"))
end

return Ship
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "./ship\")\n"));
    server.send(hover_request(3, &uri, source, "./ship\"))"));

    assert_hover_contains(server.output(), 2, "(module) ./ship -> src/ship.luau");
    let first = &response_with_id(server.output(), 2)["result"];
    assert_eq!(range_text(source, &first["range"]), "./ship");
    assert_hover_contains(server.output(), 3, "string");
    assert!(!hover_contents(server.output(), 3).contains("src/ship.luau"));
}

#[test]
fn hover_returns_required_module_bindings_and_exports() {
    let temp = TempProject::new("required-module-hover");
    let source = r#"local Player = require("player")
local Legacy = require("legacy")

local player = Player.makePlayer("Ada")
local hp = Player.defaultHp
local label = Legacy.describe("hp", hp)
print(player.hp, hp, label)
"#;
    let player = r#"type Player = { name: string, hp: number }

local function makePlayer(name: string): Player
  return { name = name, hp = 10 }
end

return {
  makePlayer = makePlayer,
  defaultHp = 10,
}
"#;
    let legacy = r#"return {
  describe = function(label, value)
    return label
  end,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/player.luau", player);
    temp.write("src/legacy.lua", legacy);

    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        hover_request(2, &uri, source, "player\")"),
        hover_request(3, &uri, source, "Player.makePlayer"),
        hover_request(4, &uri, source, "makePlayer("),
        hover_request(5, &uri, source, "defaultHp"),
        hover_request(6, &uri, source, "describe("),
        hover_request(7, &uri, source, "label = Legacy"),
    ]);

    assert_hover_contains(&output, 2, "(module) player -> src/player.luau");
    assert_hover_contains(
        &output,
        3,
        "Player: { defaultHp: number, makePlayer: (string) -> Player }",
    );
    assert_hover_contains(&output, 4, "makePlayer: (string) -> Player");
    assert!(hover_contents(&output, 4)
        .replace('\\', "/")
        .contains("src/player.luau"));
    assert_hover_contains(&output, 5, "defaultHp: number");
    assert_hover_contains(&output, 6, "describe: <a>(a, unknown) -> a");
    assert!(hover_contents(&output, 6)
        .replace('\\', "/")
        .contains("src/legacy.lua"));
    assert_hover_contains(&output, 7, "label: string");
}

#[test]
fn imported_generic_function_hover_and_signature_keep_the_scheme() {
    let temp = TempProject::new("imported-generic-function-editor");
    let source = r#"local Generic = require("./generic")
local generic_text = Generic.identity("ready")
return generic_text
"#;
    let generic = r#"local function identity<T>(value: T): T
  return value
end

return { identity = identity }
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/generic.luau", generic);

    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        hover_request(2, &uri, source, "identity(\"ready\""),
        signature_help_request(3, &uri, source, "identity(\"ready\""),
    ]);

    assert_hover_contains(&output, 2, "identity: <T>(T) -> T");
    assert_signature_label(&output, 3, "(value: string) -> string");
}

#[test]
fn imported_luadoc_generic_function_editor_surfaces_preserve_instantiation() {
    let temp = TempProject::new("imported-luadoc-generic-function-editor");
    let source = r#"local Generic = require("./generic")
local generic_text = Generic.identity("ready")
local generic_record = Generic.identity({ label = "ready" })
print(generic_text, generic_record.label)
"#;
    let generic = r#"---@generic T
---@param value T
---@return T
local function identity(value)
  return value
end
return { identity = identity }
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/generic.lua", generic);

    let uri = temp.uri_for("src/main.tua");
    let incomplete = source.replace("generic_record.label", "generic_record.");
    let mut server = TestServer::new();
    for message in [
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        hover_request(2, &uri, source, "identity(\"ready\""),
        signature_help_request(3, &uri, source, "identity(\"ready\""),
        hover_request(4, &uri, source, "generic_text = Generic.identity"),
        definition_request(5, &uri, source, "identity(\"ready\"", 3),
        did_change(&uri, &incomplete, 2),
        completion_request(6, &uri, &incomplete, "generic_record."),
    ] {
        server.send(message);
    }
    let output = server.output();

    assert_hover_contains(output, 2, "identity: <T>(T) -> T");
    assert_signature_label(output, 3, "(value: string) -> string");
    let signature = &response_with_id(output, 3)["result"]["signatures"][0];
    assert_eq!(signature["parameters"][0]["label"], "value: string");
    assert_hover_contains(output, 4, "generic_text: string");
    assert_eq!(
        response_with_id(output, 5)["result"]["uri"],
        temp.uri_for("src/generic.lua")
    );
    assert_eq!(
        completion_with_label(output, 6, "label")["detail"],
        "string"
    );
}

#[test]
fn hover_preserves_inferred_ecs_types_from_required_module_exports() {
    let temp = TempProject::new("required-ecs-module-hover");
    let source = r#"local Session = require("ecs_state")
local velocity = Session.world:get(Session.player, Session.VelocityComponent)
if velocity then
  print(velocity.x * 2, velocity.y)
end
"#;
    let ecs_state = r#"local VelocityComponent = ECS.component("Velocity", { x = "number", y = "number" })
local world = ECS.world()
local player = world:create()
world:add(player, VelocityComponent, { x = 2, y = 3 })

return {
  player = player,
  world = world,
  VelocityComponent = VelocityComponent,
}
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\n[ecs]\nenabled = true\n",
    );
    temp.write("src/main.tua", source);
    temp.write("src/ecs_state.luau", ecs_state);

    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, temp.uri(), false),
        did_open(&uri, source),
        hover_request(2, &uri, source, "player,"),
        hover_request(3, &uri, source, "VelocityComponent)"),
        hover_request(4, &uri, source, "x * 2"),
        text_document_diagnostic_request(5, &uri),
    ]);

    assert_hover_contains(&output, 2, "player: number");
    assert_hover_contains(&output, 3, "EcsComponent");
    assert_hover_contains(&output, 4, "x: number");
    assert!(document_diagnostic_items(&output, 5).is_empty());
}

#[test]
fn hover_preserves_project_inference_for_locals_copied_from_module_exports() {
    let temp = TempProject::new("required-state-machine-local-hover");
    let source = r#"local Globals = require("./global")
local flow = Globals.flow
assert(flow:pause())
local current = flow.current
print(current)
return current
"#;
    let global = r#"type Bullet = index<typeof(require("./types")), "Bullet">

local bullets = objectPool({
  create = function(): Bullet
    return { x = 0, y = 0, dx = 0, dy = 0, active = false }
  end,
  reset = function(bullet)
    bullet.x = 0
    bullet.y = 0
    bullet.dx = 0
    bullet.dy = 0
    bullet.active = false
  end,
  initial = 48,
})
local activeBullets: { Bullet } = {}
local game = store({ score = 0, shots = 0, wave = 1 })
local flow = stateMachine({
  initial = "playing",
  events = {
    { name = "pause", from = "playing", to = "paused" },
    { name = "resume", from = "paused", to = "playing" },
    { name = "finish", from = { "playing", "paused" }, to = "gameover" },
    { name = "restart", from = "gameover", to = "playing" },
  },
})

return {
  game = game,
  flow = flow,
  bullets = bullets,
  activeBullets = activeBullets,
}
"#;
    let types = r#"export type Bullet = {
  x: number,
  y: number,
  dx: number,
  dy: number,
  active: boolean,
}

type TypeExports = { Bullet: Bullet }
local function declarations(): TypeExports
  error("type-only module")
end
return declarations()
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/global.luau", global);
    temp.write("src/types.d.luau", types);

    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        hover_request(2, &uri, source, "flow ="),
        hover_request(3, &uri, source, "flow\nassert(flow:pause"),
        hover_request(4, &uri, source, "current ="),
        definition_request(5, &uri, source, "pause())", 1),
    ]);

    for request in [2, 3] {
        let contents = hover_contents(&output, request);
        for event in ["finish", "pause", "restart", "resume"] {
            assert!(contents.contains(event), "{contents}");
        }
    }
    assert_hover_contains(
        &output,
        4,
        "current: \"gameover\" | \"paused\" | \"playing\"",
    );
    assert_definition_text(
        &output,
        5,
        &temp.uri_for("src/global.luau"),
        global,
        "\"pause\"",
    );
}

#[test]
fn hover_renders_module_export_docs_and_module_path() {
    let temp = TempProject::new("documented-module-hover");
    let source = r#"local Audio = require("audio")
local ok = Audio.play("theme")

do
  local Audio = { play = function(source: string) return #source end }
  local length = Audio.play("theme")
end
"#;
    let audio = r#"--- Plays a source.
---@param source string audio source
---@return boolean success flag
local function play(source)
  return true
end

return {
  play = play,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/audio.lua", audio);

    let uri = temp.uri_for("src/main.tua");
    let provider_uri = temp.uri_for("src/audio.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "play(\"theme\")\n\n"));
    server.send(hover_request(3, &uri, source, "play(\"theme\")\nend"));

    let contents = hover_contents(server.output(), 2);
    assert!(contents.contains("```luau\nplay: (string) -> boolean\n```"));
    assert!(contents.contains("Plays a source.\naudio source\nsuccess flag"));
    assert!(contents
        .replace('\\', "/")
        .contains("Module ` src/audio.lua `"));

    let shadow = hover_contents(server.output(), 3);
    assert!(shadow.contains("play: (string) -> number"));
    assert!(!shadow.contains("Plays a source."));
    assert!(!shadow.contains("audio.lua"));

    server.send(did_open(&provider_uri, audio));
    let edited = audio.replace("Plays a source.", "Queues a source.");
    server.send(did_change(&provider_uri, &edited, 2));
    server.send(hover_request(4, &uri, source, "play(\"theme\")\n\n"));
    let contents = hover_contents(server.output(), 4);
    assert!(contents.contains("play: (string) -> boolean"));
    assert!(contents.contains("Queues a source.\naudio source\nsuccess flag"));
    assert!(!contents.contains("Plays a source."));
}
#[test]
fn hover_on_local_derived_from_two_hop_module_field_uses_project_type() {
    let temp = TempProject::new("two-hop-derived-local-hover");
    let provider = "local item = { value = 1, name = \"ready\" }\nreturn { item = item }\n";
    let facade = "local provider = require \"provider\"\nreturn provider\n";
    let main =
        "local facade = require \"facade\"\nlocal item = facade.item\nlocal derived = item.value\n";
    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    temp.write("src/provider.luau", provider);
    temp.write("src/facade.tua", facade);
    temp.write("src/main.tua", main);
    let uri = temp.uri_for("src/main.tua");
    let provider_uri = temp.uri_for("src/provider.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, main));
    server.send(hover_request(2, &uri, main, "derived ="));
    server.send(hover_request(3, &uri, main, "value\n"));
    assert_hover_contains(server.output(), 2, "derived: number");
    assert_hover_contains(server.output(), 3, "value: number");

    server.send(did_open(&provider_uri, provider));
    let edited_provider = provider.replace("value = 1", "value = \"changed\"");
    server.send(did_change(&provider_uri, &edited_provider, 2));
    server.send(hover_request(4, &uri, main, "derived ="));
    assert_hover_contains(server.output(), 4, "derived: string");
    server.send(did_change(&provider_uri, provider, 3));
    server.send(hover_request(5, &uri, main, "derived ="));
    assert_hover_contains(server.output(), 5, "derived: number");
}

#[test]
fn hover_and_diagnostics_use_project_type_database_after_edit() {
    let temp = TempProject::new("project-type-hover-after-edit");
    let source = r#"local Types = require("types")
local LuaDocTypes = require("lua_doc_types")

-- Feature: project-aware type database resolves aliases through require aliases.
local playerFromTuaModule: Types.Player? = nil

-- Feature: Lua files with LuaDoc annotations can provide types to Tua files.
local enemyFromLuaDocModule: LuaDocTypes.Enemy? = nil

local function readEnemy(enemy: LuaDocTypes.Enemy)
  local hp = enemy.hp
  local name = enemy.name
  local kind = enemy.type
  return hp, name, kind
end

return playerFromTuaModule, enemyFromLuaDocModule, readEnemy
"#;
    let edited = source.replace(
        "nil\n\n-- Feature",
        "nil\n\nlocal touched = true\n\n-- Feature",
    );
    let types = r#"export type Player = { hp: number }

return {}
"#;
    let lua_doc_types = r#"---@class Enemy
---@field hp number
---@field name string
---@field type 'friendly' | 'mad'
local Enemy = {}

return {
  Enemy = Enemy,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/types.luau", types);
    temp.write("src/lua_doc_types.lua", lua_doc_types);

    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();

    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(did_change(&uri, &edited, 2));
    server.send(hover_request(3, &uri, &edited, "Player? = nil"));
    server.send(hover_request(4, &uri, &edited, "Enemy? = nil"));
    server.send(hover_request(
        5,
        &uri,
        &edited,
        "enemyFromLuaDocModule: LuaDocTypes",
    ));
    server.send(hover_request(6, &uri, &edited, "hp = enemy.hp"));
    server.send(hover_request(7, &uri, &edited, "name = enemy.name"));
    server.send(hover_request(8, &uri, &edited, "kind = enemy.type"));

    assert_eq!(last_published_diagnostics(server.output(), &uri).len(), 0);
    assert_hover_contains(server.output(), 3, "export type Player = { hp: number }");
    assert_hover_contains(server.output(), 4, "Enemy: Enemy");
    assert_hover_contains(server.output(), 5, "enemyFromLuaDocModule: Enemy?");
    assert_hover_contains(server.output(), 6, "hp: number");
    assert_hover_contains(server.output(), 7, "name: string");
    assert_hover_contains(server.output(), 8, "kind: \"friendly\" | \"mad\"");

    let invalid = edited.replace(
        "return hp, name, kind",
        "local numeric: number = kind\n  return numeric, name, kind",
    );
    server.send(did_change(&uri, &invalid, 3));
    let diagnostics = last_published_diagnostics(server.output(), &uri);
    assert_eq!(diagnostic_codes(&diagnostics), ["TL1100"]);
    assert_eq!(range_text(&invalid, &diagnostics[0]["range"]), "kind");
    assert!(diagnostics[0]["message"]
        .as_str()
        .unwrap()
        .contains("'\"friendly\" | \"mad\"' could not be converted into 'number'"));
    server.send(did_change(&uri, &edited, 4));
    assert!(last_published_diagnostics(server.output(), &uri).is_empty());
}

#[test]
fn imported_event_parameter_hover_reaches_project_inference() {
    let temp = TempProject::new("signal-parameter-project-hover");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/events.luau", "return { enemies = signal() }\n");
    temp.write(
        "src/combat.tua",
        r#"local Events = require "events"
local EnemyEvents = Events.enemies
EnemyEvents:emit("hit", vec2(1, 2))
"#,
    );
    let source = r#"local Events = require "events"
local EnemyEvents = Events.enemies
EnemyEvents:on("hit", function(position)
  print(position.x)
end)
"#;
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "position.x"));
    assert_hover_contains(server.output(), 2, "position: Vec2");
    server.send(hover_request(3, &uri, source, "x)"));
    assert_hover_contains(server.output(), 3, "x: number");
    server.send(text_document_diagnostic_request(4, &uri));
    assert!(document_diagnostic_items(server.output(), 4).is_empty());

    let invalid = source.replace(".x", ".missingField");
    server.send(did_change(&uri, &invalid, 2));
    server.send(text_document_diagnostic_request(5, &uri));
    assert_eq!(
        diagnostic_codes(&document_diagnostic_items(server.output(), 5)),
        ["TL1100"]
    );
}

#[test]
fn imported_ecs_component_result_hover_keeps_schema_in_project() {
    let temp = TempProject::new("imported-ecs-component-result-hover");
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\nout = 'build'\n",
    );
    temp.write(
        "src/components.luau",
        "local Position = ECS.component(\"Position\", { x = \"number\" })\nreturn { Position = Position }\n",
    );
    let source = r#"local C = require "components"
local world = ecs.world()
local entity = world:create()
local position = world:get(entity, C.Position)
print(position)
if position then
  print(position.x)
end
"#;
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "position)"));
    assert_hover_contains(server.output(), 2, "position: { x: number }?");
    server.send(hover_request(3, &uri, source, "x)"));
    assert_hover_contains(server.output(), 3, "x: number");
    server.send(text_document_diagnostic_request(4, &uri));
    assert!(document_diagnostic_items(server.output(), 4).is_empty());
}

#[test]
fn imported_prototype_methods_keep_documentation_types_and_definition() {
    let project = TempProject::new("imported-prototype-methods");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let writer = r#"--!strict
local Writer = {}
Writer.__index = Writer

local function newWriter()
  return setmetatable({ width = 0 }, Writer)
end

type Writer = typeof(newWriter())

--- Appends a word.
---@param word string A word.
function Writer.append(self: Writer, word: string)
  self.width += #word
end

function Writer.getDimensions(self: Writer)
  return self.width, 8
end

return { new = newWriter }
"#;
    let source = r#"--!strict
local Writer = require("./writer")
local dialogue = { writer = Writer.new() }
dialogue.writer:append("Quack")
local width, height = dialogue.writer:getDimensions()
print(width, height)
"#;
    project.write("src/writer.luau", writer);
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let writer_uri = project.uri_for("src/writer.luau");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));

    server.send(completion_request(2, &uri, source, "dialogue.writer:"));
    let mut labels = completion_labels(server.output(), 2);
    labels.sort_unstable();
    assert_eq!(labels, ["append", "getDimensions"]);
    server.send(completion_request(3, &uri, source, "dialogue.writer:ap"));
    let append = completion_with_label(server.output(), 3, "append");
    assert_eq!(append["textEdit"]["newText"], "append");
    assert_eq!(range_text(source, &append["textEdit"]["range"]), "append");
    server.send(hover_request(4, &uri, source, "append(\"Quack\""));
    assert_hover_contains(server.output(), 4, "append: (Writer, string) -> ()");
    assert_hover_contains(server.output(), 4, "Appends a word.");
    assert_hover_contains(server.output(), 4, "**@param** word string A word.");
    server.send(hover_request(5, &uri, source, "getDimensions()"));
    assert_hover_contains(
        server.output(),
        5,
        "getDimensions: (Writer) -> (number, number)",
    );
    server.send(signature_help_request(6, &uri, source, "append("));
    assert_signature_label(server.output(), 6, "(word: string) -> ()");
    assert_eq!(
        response_with_id(server.output(), 6)["result"]["signatures"][0]["parameters"][0]
            ["documentation"]["value"],
        "A word."
    );
    server.send(definition_request(7, &uri, source, "append(\"Quack\"", 0));
    assert_definition_text(server.output(), 7, &writer_uri, writer, "append");
    server.send(text_document_diagnostic_request(8, &uri));
    assert!(document_diagnostic_items(server.output(), 8).is_empty());

    let revised = writer
        .replace("--- Appends a word.\n", "")
        .replace("A word.", "The updated word.");
    server.send(did_open(&writer_uri, &revised));
    server.send(hover_request(9, &uri, source, "append(\"Quack\""));
    assert_hover_contains(
        server.output(),
        9,
        "**@param** word string The updated word.",
    );
    assert!(!hover_contents(server.output(), 9).contains("Appends a word."));
    server.send(did_close(&writer_uri));
    server.send(hover_request(10, &uri, source, "append(\"Quack\""));
    assert_eq!(
        hover_contents(server.output(), 4),
        hover_contents(server.output(), 10)
    );
}

#[test]
fn negative_else_guard_uses_shared_hover_and_completion() {
    let project = TempProject::new("negative-else-guard");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = "type Point = { x: number }\nlocal function sum(a: Point | nil, b: Point | nil): number\n  if not a or not b then return 0 else\n    local value = a.x\n    return b.x\n  end\nend\n";
    let uri = project.uri_for("src/main.tua");
    project.write("src/main.tua", source);
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "a."));
    let mut hover = hover_request(3, &uri, source, "return b.");
    hover["params"]["position"] = lsp_position_after(source, "return b.");
    server.send(hover);
    assert_completion_labels(server.output(), 2, ["x"]);
    assert_hover_contains(server.output(), 3, "number");
}

#[test]
fn dialogue_import_exposes_typed_snapshot_hover() {
    let temp = TempProject::new("dialogue-hover");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = "local Dialogue = require('tuadialogue')\nlocal player = Dialogue.new({ entry = 'end', nodes = { ['end'] = { kind = 'end' } } })\nlocal view = player:snapshot()\nlocal generation = view.generation\n";
    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "generation\n"));
    assert_hover_contains(server.output(), 2, "generation: number");
}

#[test]
fn dialogue_builtin_exposes_typed_snapshot_hover() {
    let temp = TempProject::new("dialogue-hover");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = "local player = Dialogue.new({ entry = 'end', nodes = { ['end'] = { kind = 'end' } } })\nlocal view = player:snapshot()\nlocal generation = view.generation\n";
    temp.write("src/main.tua", source);
    let uri = temp.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "generation\n"));
    assert_hover_contains(server.output(), 2, "generation: number");
}

#[test]
fn dialogue_shared_characters_have_editor_queries_and_safe_formatting() {
    let temp = TempProject::new("dialogue-characters");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let characters = "return { Guide = { name = 'Guide' } }\n";
    temp.write("src/characters.tua", characters);
    let source = "@dialogue 1\n@characters Cast \"characters\"\n[start]\n// @id hello\nCast.Guide: Hello (end)\n";
    temp.write("src/intro.tdialogue", source);
    let uri = temp.uri_for("src/intro.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(hover_request(2, &uri, source, "Cast.Guide"));
    assert_hover_contains(server.output(), 2, "name: string");
    assert_hover_contains(server.output(), 2, "Display name: Guide");
    server.send(completion_request(3, &uri, source, "Cast."));
    assert_completion_labels(server.output(), 3, ["Guide"]);
    let completion = completion_with_label(server.output(), 3, "Guide");
    assert_eq!(completion["textEdit"]["newText"], "Guide");
    assert_eq!(
        completion["textEdit"]["range"]["start"],
        json!({"line": 4, "character": 5})
    );
    assert_eq!(
        completion["textEdit"]["range"]["end"],
        json!({"line": 4, "character": 10})
    );
    server.send(definition_request(4, &uri, source, "Cast.Guide", 6));
    let response = response_with_id(server.output(), 4);
    assert!(
        response.to_string().contains("characters.tua"),
        "{response}"
    );
    server.send(
        json!({"jsonrpc":"2.0", "id":5, "method":"textDocument/formatting", "params":{
            "textDocument":{"uri":uri}, "options":{"tabSize":2,"insertSpaces":true}
        }}),
    );
    assert_eq!(response_with_id(server.output(), 5)["result"], json!([]));
    let character_uri = temp.uri_for("src/characters.tua");
    server.send(did_open(&character_uri, characters));
    server.send(did_change(
        &character_uri,
        "return { Traveler = { name = 'Traveler' } }",
        2,
    ));
    server.send(completion_request(6, &uri, source, "Cast."));
    assert_completion_labels(server.output(), 6, ["Traveler"]);
    let incomplete = source.replace("Cast.Guide: Hello (end)", "Cast.");
    server.send(did_change(&uri, &incomplete, 2));
    server.send(completion_request(7, &uri, &incomplete, "Cast."));
    assert_completion_labels(server.output(), 7, ["Traveler"]);
}

#[test]
fn rich_dialogue_marks_use_utf16_editor_ranges_and_unsaved_opt_in() {
    let temp = TempProject::new("dialogue-rich-marks");
    temp.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n@text rich\n[start]\n// @id hello\n: é🦆[em]Hi[/em][sp\n";
    temp.write("src/rich.tdialogue", source);
    let uri = temp.uri_for("src/rich.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(hover_request(2, &uri, source, "em]Hi"));
    assert_hover_contains(server.output(), 2, "emphasis");
    let hover = &response_with_id(server.output(), 2)["result"];
    assert_eq!(hover["range"]["start"], json!({"line":4,"character":5}));
    server.send(completion_request(3, &uri, source, "[sp"));
    assert_completion_labels(server.output(), 3, ["speed"]);
    assert_eq!(
        completion_with_label(server.output(), 3, "speed")["textEdit"]["newText"],
        "speed=30]"
    );
    let plain = source.replace("@text rich", "// plain");
    server.send(did_change(&uri, &plain, 2));
    server.send(completion_request(4, &uri, &plain, "[sp"));
    assert_completion_labels(server.output(), 4, []);
}

#[test]
fn dialogue_flow_targets_use_full_utf16_ranges_and_unsaved_labels() {
    let temp = TempProject::new("dialogue-flow");
    temp.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n[start]\n// @id hello\n: Hello\n// @id go\n-> é🦆 Go [target:finish.good-end]\n[finish.good-end]\n// @id done\n: Done (end)\n";
    temp.write("src/scene.tdialogue", source);
    let uri = temp.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(completion_request(2, &uri, source, "target:finish."));
    assert_completion_labels(server.output(), 2, ["finish.good-end"]);
    let item = completion_with_label(server.output(), 2, "finish.good-end");
    let edit = &item["textEdit"];
    assert_eq!(edit["newText"], "finish.good-end");
    assert_eq!(edit["range"]["start"], json!({"line":5,"character":18}));
    assert_eq!(edit["range"]["end"], json!({"line":5,"character":33}));
    server.send(hover_request(3, &uri, source, "finish.good-end"));
    assert_hover_contains(server.output(), 3, "dialogue label: finish.good-end");
    assert_hover_contains(server.output(), 3, "Opening line");
    assert_hover_contains(server.output(), 3, "Done");
    server.send(definition_request(4, &uri, source, "finish.good-end", 3));
    let result = &response_with_id(server.output(), 4)["result"];
    assert!(result.to_string().contains("scene.tdialogue"), "{result}");
    assert_eq!(result["range"]["start"], json!({"line":6,"character":1}));
    assert_eq!(result["range"]["end"], json!({"line":6,"character":16}));
    let changed = source.replace("[finish.good-end]", "[finish.other-end]");
    server.send(did_change(&uri, &changed, 2));
    server.send(completion_request(5, &uri, &changed, "target:finish."));
    assert_completion_labels(server.output(), 5, ["finish.other-end"]);
}

#[test]
fn dialogue_placeholder_queries_replace_names_and_follow_unsaved_bindings() {
    let temp = TempProject::new("dialogue-placeholders");
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/context.tua", "return Dialogue.context({ facts = Save.shape(Save.record({ name = Save.string('') })), locals = Save.shape(Save.record({})) })");
    let source = "@dialogue 1\n@context \"context\"\n@bind   player context.name\n[start]\n// @id hello\n: é🦆 %{player} (end)\n";
    temp.write("src/scene.tdialogue", source);
    let uri = temp.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(completion_request(2, &uri, source, "%{pla"));
    assert_completion_labels(server.output(), 2, ["player"]);
    let item = completion_with_label(server.output(), 2, "player");
    let edit = &item["textEdit"];
    assert_eq!(edit["newText"], "player");
    assert_eq!(edit["range"]["start"], json!({"line":5,"character":8}));
    assert_eq!(edit["range"]["end"], json!({"line":5,"character":14}));
    server.send(definition_request(3, &uri, source, "%{player", 4));
    let target = &response_with_id(server.output(), 3)["result"];
    assert_eq!(target["uri"], uri);
    assert_eq!(target["range"]["start"], json!({"line":2,"character":8}));
    let changed = source.replace("@bind   player", "@bind   playerName");
    server.send(did_change(&uri, &changed, 2));
    server.send(completion_request(4, &uri, &changed, "%{pla"));
    assert_completion_labels(server.output(), 4, ["playerName"]);
}

#[test]
fn dialogue_document_formatting_uses_overlay_and_keeps_prose_literal() {
    let temp = TempProject::new("dialogue-format");
    temp.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n[start]\n// @id hello\n: Disk (end)\n";
    temp.write("src/scene.tdialogue", source);
    let uri = temp.uri_for("src/scene.tdialogue");
    let edited = "  @dialogue 1\n  [start]\n  // @id hello\n  :  é🦆  Unsaved (end)\n";
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    let mut open = did_open(&uri, edited);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let request = |id| {
        json!({"jsonrpc":"2.0", "id":id, "method":"textDocument/formatting", "params":{
            "textDocument":{"uri":uri}, "options":{"tabSize":4,"insertSpaces":true}
        }})
    };
    server.send(request(2));
    let edits = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap();
    assert_eq!(edits.len(), 1);
    assert_eq!(
        edits[0]["newText"],
        "@dialogue 1\n[start]\n// @id hello\n:  é🦆  Unsaved (end)\n"
    );
    server.send(did_change(&uri, "@dialogue 1\n[start]", 2));
    server.send(request(3));
    assert!(response_with_id(server.output(), 3)["result"].is_null());
}

#[test]
fn dialogue_flow_rename_uses_unsaved_targets_and_utf16_ranges() {
    let project = TempProject::new("dialogue-flow-rename");
    project.write("tua.toml", "source = 'src'\n");
    let disk = "@dialogue 1\n[start]\n// @id hello\n: Disk (end)\n";
    project.write("src/scene.tdialogue", disk);
    let source =
        "@dialogue 1\n[start]\n// @id hello\n: Hello\n// @id go\n-> é🦆 Go [target:start]\n";
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(prepare_rename_request(2, &uri, source, "target:start", 9));
    let prepared = response_with_id(server.output(), 2)["result"].clone();
    assert_eq!(prepared["placeholder"], "start");
    assert_eq!(prepared["range"]["start"], json!({"line":5,"character":18}));
    assert_eq!(prepared["range"]["end"], json!({"line":5,"character":23}));
    server.send(rename_request(
        3,
        &uri,
        source,
        "target:start",
        9,
        "shop.done-end",
    ));
    let changes = &response_with_id(server.output(), 3)["result"]["changes"];
    assert_eq!(changes.as_object().unwrap().len(), 1);
    assert_eq!(changes[&uri].as_array().unwrap().len(), 2);
    assert_eq!(changes[&uri][1]["range"], prepared["range"]);
    server.send(references_request(
        4,
        &uri,
        source,
        "target:start",
        9,
        false,
    ));
    assert_eq!(
        response_with_id(server.output(), 4)["result"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let invalid = format!("{source}[start]\n");
    server.send(did_change(&uri, &invalid, 2));
    server.send(rename_request(5, &uri, &invalid, "target:start", 9, "next"));
    assert!(response_with_id(server.output(), 5)["result"].is_null());
    server.send(did_change(&uri, source, 3));
    server.send(rename_request(6, &uri, source, "target:start", 9, "next"));
    assert!(response_with_id(server.output(), 6)["result"]["changes"].is_object());
}

#[test]
fn dialogue_directive_completion_and_hover_use_source_owned_ranges() {
    let project = TempProject::new("dialogue-directive-completion");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = "@dialogue 1\n@context \"story\"\n[start]\n  @branch context.ready [target:yes] [else:no]\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(completion_request(2, &uri, source, "@br"));
    assert_completion_labels(server.output(), 2, ["@branch"]);
    let item = completion_with_label(server.output(), 2, "@branch");
    assert_eq!(item["textEdit"]["newText"], "@branch");
    assert_eq!(
        item["textEdit"]["range"]["start"],
        lsp_position_with_offset(source, "@branch", 0)
    );
    assert_eq!(
        item["textEdit"]["range"]["end"],
        lsp_position_with_offset(source, "@branch", 7)
    );
    server.send(hover_request(3, &uri, source, "@branch"));
    assert_hover_contains(server.output(), 3, "[else:no]");
    let changed = "@dialogue 1\n[start]\n// @id greeting\n: Hello (end)\n@event revealed 0 pulse\n";
    server.send(did_change(&uri, changed, 2));
    server.send(completion_request(4, &uri, changed, "rev"));
    assert_completion_labels(server.output(), 4, ["revealed"]);
    server.send(hover_request(5, &uri, changed, "revealed"));
    assert_hover_contains(server.output(), 5, "full-reveal");
}

#[test]
fn dialogue_contract_completion_replaces_whole_tokens_with_utf16_ranges() {
    let project = TempProject::new("dialogue-contract-completion");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/events.tua", "return Dialogue.events({ reward = Save.shape(Save.record({ coins = Save.number(0), count = Save.number(0) })), reminder = Save.shape(Save.record({})) })");
    let source = "@dialogue 1\n@events \"events\"\n[start]\n// @id hello\n: Hi (end)\n@emit shown 0 reward {\"note\":\"é🦆\", \"coins\":1}\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(completion_request(2, &uri, source, "0 re"));
    assert_completion_labels(server.output(), 2, ["reminder", "reward"]);
    server.send(completion_request(3, &uri, source, "\"co"));
    assert_completion_labels(server.output(), 3, ["coins", "count"]);
    let count = completion_with_label(server.output(), 3, "count");
    assert_eq!(count["textEdit"]["newText"], "count");
    assert_eq!(
        count["textEdit"]["range"]["start"],
        lsp_position_with_offset(source, "coins", 0)
    );
    assert_eq!(
        count["textEdit"]["range"]["end"],
        lsp_position_with_offset(source, "coins", 5)
    );
}

#[test]
fn dialogue_context_path_completion_preserves_parent_and_suffix_with_unicode() {
    let project = TempProject::new("dialogue-context-path");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let context = "return Dialogue.context({ facts = Save.shape(Save.record({ player = Save.record({ name = Save.string(\"\"), nickname = Save.string(\"\") }) })), locals = Save.shape(Save.record({})) })";
    project.write("src/context.tua", context);
    let source = "@dialogue 1\n@context \"context\"\n[start]\n@branch \"é🦆\" != \"\" and context.player.name != \"\" [target:start] [else:start]\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(completion_request(2, &uri, source, "context.player.n"));
    assert_completion_labels(server.output(), 2, ["name", "nickname"]);
    let item = completion_with_label(server.output(), 2, "nickname");
    assert_eq!(item["textEdit"]["newText"], "nickname");
    assert_eq!(
        item["textEdit"]["range"]["start"],
        lsp_position_with_offset(source, "player.name", 7)
    );
    assert_eq!(
        item["textEdit"]["range"]["end"],
        lsp_position_with_offset(source, "player.name", 11)
    );
    let context_uri = project.uri_for("src/context.tua");
    server.send(did_open(&context_uri, context));
    server.send(did_change(
        &context_uri,
        &context.replace("nickname", "newName"),
        2,
    ));
    server.send(completion_request(3, &uri, source, "context.player.n"));
    assert_completion_labels(server.output(), 3, ["name", "newName"]);
}

#[test]
fn dialogue_expression_completion_replaces_dotted_names_and_rejects_bad_attachment() {
    let project = TempProject::new("dialogue-expression-authoring");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let cast = "return { Guide = { name = 'Guide', expressions = { ['face.happy-id'] = { portrait = 'happy.png' }, ['face.half'] = { portrait = 'half.png' } } } }";
    project.write("src/cast.tua", cast);
    project.write("src/forward.tua", "return require('cast')");
    let source = "@dialogue 1\n@characters Cast \"forward\"\n[start]\n// @id hello\nCast.Guide: é🦆 Hello (end)\n@expression face.happy-id\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    server.send(completion_request(2, &uri, source, "@expression face.ha"));
    assert_completion_labels(server.output(), 2, ["face.half", "face.happy-id"]);
    let item = completion_with_label(server.output(), 2, "face.half");
    assert_eq!(item["textEdit"]["newText"], "face.half");
    assert_eq!(
        item["textEdit"]["range"]["start"],
        lsp_position_with_offset(source, "face.happy-id", 0)
    );
    assert_eq!(
        item["textEdit"]["range"]["end"],
        lsp_position_with_offset(source, "face.happy-id", 13)
    );
    let cast_uri = project.uri_for("src/cast.tua");
    server.send(did_open(&cast_uri, cast));
    server.send(did_change(
        &cast_uri,
        &cast.replace("face.half", "face.halo"),
        2,
    ));
    server.send(completion_request(3, &uri, source, "@expression face.ha"));
    assert_completion_labels(server.output(), 3, ["face.halo", "face.happy-id"]);
    let invalid = source.replace(
        "@expression face.happy-id",
        "@expression face.happy-id\n@expression face.ha",
    );
    server.send(did_change(&uri, &invalid, 2));
    server.send(completion_request(
        4,
        &uri,
        &invalid,
        "face.happy-id\n@expression face.ha",
    ));
    assert_completion_labels(server.output(), 4, []);
}

#[test]
fn dialogue_voice_completion_and_references_respect_json_unicode_and_project_scope() {
    let project = TempProject::new("dialogue-voice-authoring");
    project.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n[start]\n// @id a\n: Hello (end)\n@voice {\"sourceLocale\":\"é🦆\",\"cue\":\"guide.hello\",\"fallback\":\"silent\"}\n";
    project.write("src/a.tdialogue", source);
    project.write("src/b.tdialogue", &source.replace("// @id a", "// @id b"));
    project.write("src/nested/tua.toml", "source = 'src'\n");
    project.write(
        "src/nested/src/c.tdialogue",
        &source.replace("guide.hello", "guide.hidden"),
    );
    let uri = project.uri_for("src/a.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    let mut open = did_open(&uri, source);
    open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(open);
    let nested_uri = project.uri_for("src/nested/src/c.tdialogue");
    let nested_source = source.replace("guide.hello", "guide.hidden");
    let mut nested_open = did_open(&nested_uri, &nested_source);
    nested_open["params"]["textDocument"]["languageId"] = json!("tdialogue");
    server.send(nested_open);
    server.send(completion_request(2, &uri, source, "guide.h"));
    assert_completion_labels(server.output(), 2, ["guide.hello"]);
    let item = completion_with_label(server.output(), 2, "guide.hello");
    assert_eq!(item["textEdit"]["newText"], "guide.hello");
    assert_eq!(
        item["textEdit"]["range"]["start"],
        lsp_position_with_offset(source, "guide.hello", 0)
    );
    assert_eq!(
        item["textEdit"]["range"]["end"],
        lsp_position_with_offset(source, "guide.hello", 11)
    );
    server.send(references_request(3, &uri, source, "guide.hello", 7, false));
    assert_eq!(
        response_with_id(server.output(), 3)["result"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let other_uri = project.uri_for("src/b.tdialogue");
    server.send(did_open(
        &other_uri,
        &source.replace("// @id a", "// @id b"),
    ));
    server.send(did_change(
        &other_uri,
        &source
            .replace("// @id a", "// @id b")
            .replace("guide.hello", "guide.hi"),
        2,
    ));
    server.send(completion_request(4, &uri, source, "guide.h"));
    assert_completion_labels(server.output(), 4, ["guide.hello", "guide.hi"]);
    server.send(completion_request(
        5,
        &nested_uri,
        &nested_source,
        "guide.h",
    ));
    assert_completion_labels(server.output(), 5, ["guide.hidden"]);
}

#[test]
fn dialogue_external_entry_diagnostics_and_rename_use_overlay_ranges() {
    let project = TempProject::new("dialogue-entry-diagnostics");
    project.write("tua.toml", "source = 'src'\n");
    let source = "@dialogue 1\n[start]\n// @id first\n: First (end)\n[external]\n// @id external.text\n: External (end)\n";
    project.write("src/scene.tdialogue", source);
    let uri = project.uri_for("src/scene.tdialogue");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));
    let diagnostics = &response_with_id(server.output(), 2)["result"]["items"];
    assert_eq!(diagnostics.as_array().unwrap().len(), 1);
    assert_eq!(diagnostics[0]["severity"], 2);
    assert_eq!(
        diagnostics[0]["range"]["start"],
        json!({"line":4,"character":1})
    );
    let overlay = source.replace("@dialogue 1", "@dialogue 1\n@entry external");
    server.send(did_change(&uri, &overlay, 2));
    server.send(text_document_diagnostic_request(3, &uri));
    assert!(response_with_id(server.output(), 3)["result"]["items"]
        .as_array()
        .unwrap()
        .is_empty());
    server.send(rename_request(
        4,
        &uri,
        &overlay,
        "@entry external",
        10,
        "host-start",
    ));
    let edits = &response_with_id(server.output(), 4)["result"]["changes"][&uri];
    assert_eq!(edits.as_array().unwrap().len(), 2);
    assert_eq!(edits[0]["range"]["start"], json!({"line":1,"character":7}));
    assert_eq!(edits[0]["newText"], "host-start");
}
