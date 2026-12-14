use super::*;

#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_returns_known_function_signature() {
    let uri = "file:///tmp/signature-help.luau";
    let source = r#"type Player = { hp: number }

local player: Player = { hp = 10 }

---@param target Player player receiving damage
---@param amount number damage amount
---@return Player updated player
local function damage(target: Player, amount: number): Player
  return target
end

damage(player, 
"#;
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    server.send(signature_help_request(2, uri, source, "damage(player, "));
    let response = response_with_id(server.output(), 2);

    assert_eq!(
        response["result"]["signatures"][0]["label"], "(target: Player, amount: number) -> Player",
        "{response}"
    );
    assert_eq!(response["result"]["activeSignature"], 0);
    assert_eq!(response["result"]["activeParameter"], 1);
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][0]["label"],
        "target: Player"
    );
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][1]["label"],
        "amount: number"
    );
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][0]["documentation"]["value"],
        "player receiving damage"
    );
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][1]["documentation"]["value"],
        "damage amount"
    );

    let inert = source
        .replace("---@param target", "local example = [=[\n---@param target")
        .replace("local function damage", "]=]\nlocal function damage");
    server.send(did_change(uri, &inert, 2));
    server.send(signature_help_request(3, uri, &inert, "damage(player, "));
    let parameters = response_with_id(server.output(), 3)["result"]["signatures"][0]["parameters"]
        .as_array()
        .unwrap();
    assert!(parameters
        .iter()
        .all(|parameter| parameter["documentation"].is_null()));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_displays_generic_binders_and_instantiated_call_types() {
    let project = TempProject::new("adopted-generic-signatures");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let source = r#"local function identity<T>(value: T): T
    return value
end

local function pair<T, U>(first: T, second: U): T
    return first
end

local number = pair(1, 2)
local text = identity("text")
return number, text
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_root(1, project.uri()),
        did_open(&uri, source),
        signature_help_request(2, &uri, source, "pair("),
        signature_help_request(3, &uri, source, "identity(\"text\""),
    ]);

    assert_signature_label(&output, 2, "<T, U>(first: T, second: U) -> T");
    assert_signature_label(&output, 3, "(value: string) -> string");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_returns_native_function_alias_names_and_typed_varargs() {
    let uri = "file:///tmp/native-function-type-signature-help.luau";
    let source = r#"type Handler = (value: number, ...string) -> string
local function handle(value: number, ...: string): string
  return tostring(value)
end
local handler: Handler = handle

handler(1,
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        signature_help_request(2, uri, source, "handler(1,"),
    ]);
    let response = response_with_id(&output, 2);

    assert_eq!(
        response["result"]["signatures"][0]["label"],
        "(value: number, ...string) -> string"
    );
    assert_eq!(response["result"]["activeParameter"], 1);
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][0]["label"],
        "value: number"
    );
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][1]["label"],
        "...: string"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn nested_prototype_timer_keeps_checked_completion_and_signature_after_edits() {
    let project = TempProject::new("prototype-timer-contract");
    let timer = r#"type TimerState = {
  pending: { () -> () },
}

local Timer = {}

function Timer.after(self: TimerState, delay: number, action: () -> ()): () -> ()
  local cancelled = false
  table.insert(self.pending, function()
    if not cancelled and delay >= 0 then
      action()
    end
  end)
  return function()
    cancelled = true
  end
end

local function newTimer()
  local state: TimerState = { pending = {} }
  return setmetatable(state, { __index = Timer })
end

return { new = newTimer }
"#;
    let source = r#"local Timer = require("./timer")
local director = { timer = Timer.new() }
local ran = false
local cancel = director.timer:after(1, function()
  ran = true
end)
cancel()
director.timer.pending[1]()
assert(not ran)
"#;
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/timer.luau", timer);
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(completion_request(2, &uri, source, "director.timer:af"));
    server.send(signature_help_request(
        3,
        &uri,
        source,
        "director.timer:after(1,",
    ));

    let expected = "(delay: number, action: () -> ()) -> () -> ()";
    assert_completion_labels(server.output(), 2, ["after"]);
    assert_signature_label(server.output(), 3, expected);

    let unsaved = source.replace("after(1,", "after(2,");
    server.send(did_change(&uri, &unsaved, 2));
    server.send(completion_request(4, &uri, &unsaved, "director.timer:af"));
    server.send(signature_help_request(
        5,
        &uri,
        &unsaved,
        "director.timer:after(2,",
    ));
    assert_completion_labels(server.output(), 4, ["after"]);
    assert_signature_label(server.output(), 5, expected);
    assert_eq!(
        response_with_id(server.output(), 5)["result"]["activeParameter"],
        1
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_returns_signal_event_payload_signature() {
    let project = TempProject::new("signal-signature-help");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    let uri = project.uri_for("src/main.tua");
    let source = r#"type Player = {
  name: string,
  hp: number,
}

local events = signal()
events:on("player.hit", function(player: Player, damage: number)
  player.hp -= damage
end)

events:emit("player.hit",
"#;
    project.write("src/main.tua", source);
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(&uri, source),
        signature_help_request(2, &uri, source, "events:emit(\"player.hit\","),
    ]);
    let response = response_with_id(&output, 2);

    assert_eq!(
        response["result"]["signatures"][0]["label"],
        "(\"player.hit\", player: { hp: number, name: string }, damage: number) -> ()",
        "{response}"
    );
    assert_eq!(response["result"]["activeSignature"], 0);
    assert_eq!(response["result"]["activeParameter"], 1);
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][1]["label"],
        "player: { hp: number, name: string }"
    );
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][2]["label"],
        "damage: number"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn signal_emit_signature_tracks_names_from_unannotated_cross_module_listeners() {
    let project = TempProject::new("signal-signature-listener-names");
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/events.luau", "return signal()\n");
    let main = r#"local events = require("./events")
events:emit("score", 7, true)
"#;
    let listeners = r#"local events = require("./events")
events:on("score", function(total, final)
  local score: number = total
  local done: boolean = final
end)
"#;
    project.write("src/main.tua", main);
    project.write("src/listeners.luau", listeners);
    let main_uri = project.uri_for("src/main.tua");
    let listener_uri = project.uri_for("src/listeners.luau");
    let conflict = format!("{listeners}events:once(\"score\", function(other, final) end)\n");
    let renamed = listeners.replace("total", "points");
    let signature = |id| signature_help_request(id, &main_uri, main, "events:emit(\"score\", ");
    let mut server = TestServer::new();
    for message in [
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(&main_uri, main),
        did_open(&listener_uri, listeners),
        signature(2),
        did_change(&listener_uri, &conflict, 2),
        signature(3),
        did_change(&listener_uri, &renamed, 3),
        signature(4),
    ] {
        server.send(message);
    }
    let incomplete = format!("{main}\n-- Next emission\nevents:emit(\"score\", )\n");
    server.send(did_change(&main_uri, &incomplete, 2));
    server.send(signature_help_request(
        5,
        &main_uri,
        &incomplete,
        "-- Next emission\nevents:emit(\"score\", ",
    ));
    let output = server.output();
    for (id, label) in [
        (2, "(\"score\", total: number, final: boolean) -> ()"),
        (3, "(\"score\", number, final: boolean) -> ()"),
        (4, "(\"score\", points: number, final: boolean) -> ()"),
        (5, "(\"score\", points: number, final: boolean) -> ()"),
    ] {
        assert_signature_label(output, id, label);
        assert_eq!(response_with_id(output, id)["result"]["activeParameter"], 1);
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_accepts_trigger_context() {
    let project = TempProject::new("signature-help-trigger");
    let uri = &project.uri_for("main.luau");
    let source = r#"local function damage(target: number, amount: number): number
  return target - amount
end

local result = damage(
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        signature_help_trigger_request(2, uri, source, "result = damage(", "("),
    ]);
    let response = response_with_id(&output, 2);

    assert_eq!(
        response["result"]["signatures"][0]["label"],
        "(target: number, amount: number) -> number"
    );
    assert_eq!(response["result"]["activeSignature"], 0);
    assert_eq!(response["result"]["activeParameter"], 0);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_accepts_retrigger_context() {
    let project = TempProject::new("signature-help-retrigger");
    let uri = &project.uri_for("main.luau");
    let source = r#"local function damage(target: number, amount: number): number
  return target - amount
end

damage(10,
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        signature_help_retrigger_request(2, uri, source, "damage(10,", ")"),
    ]);
    let response = response_with_id(&output, 2);

    assert_eq!(
        response["result"]["signatures"][0]["label"],
        "(target: number, amount: number) -> number"
    );
    assert_eq!(response["result"]["activeParameter"], 1);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_retrigger_recomputes_outer_call_after_nested_close() {
    let project = TempProject::new("signature-help-retrigger-nested-close");
    let uri = &project.uri_for("main.luau");
    let source = r#"local function load(path: string): string
  return path
end

type Wrapper = ((value: string) -> string) & ((value: string, amount: number) -> string)
local wrap: Wrapper = function(value: string, _amount: number?): string
  return value
end

wrap(load("asset.png")
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        signature_help_retrigger_request(2, uri, source, r#"load("asset.png")"#, ")"),
    ]);
    let response = response_with_id(&output, 2);

    assert_eq!(
        response["result"]["signatures"][0]["label"],
        "(value: string) -> string"
    );
    assert_eq!(
        response["result"]["signatures"][1]["label"],
        "(value: string, amount: number) -> string"
    );
    assert_eq!(response["result"]["activeSignature"], 0);
    assert_eq!(response["result"]["activeParameter"], 0);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_returns_lua_doc_overloads() {
    let project = TempProject::new("stock-luacats-signature-overload");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    project.write(
        "src/loader.lua",
        r#"---@overload fun(path: string): Image
---@overload fun(path: string, mode: "stream"): Source
local function load(path, mode)
  if mode == "stream" then
    return love.audio.newSource(path, "stream")
  end
  return love.graphics.newImage(path)
end

return { load = load }
"#,
    );
    let source = r#"local Loader = require("./loader")
Loader.load("assets/jump.wav",
"#;
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send(did_open(&uri, source));
    server.send(signature_help_request(
        2,
        &uri,
        source,
        "load(\"assets/jump.wav\",",
    ));
    let response = response_with_id(server.output(), 2);

    let signatures = response["result"]["signatures"]
        .as_array()
        .unwrap_or_else(|| panic!("expected checked LuaCATS signatures: {response}"));
    assert_eq!(signatures.len(), 2);
    assert_eq!(
        response["result"]["signatures"][0]["label"],
        "(path: string) -> Image"
    );
    assert_eq!(
        response["result"]["signatures"][1]["label"],
        "(path: string, mode: \"stream\") -> Source"
    );
    assert_eq!(response["result"]["activeSignature"], 1);
    assert_eq!(response["result"]["activeParameter"], 1);

    let auto_closed = source.replace(",\n", ",)\n");
    server.send(did_change(&uri, &auto_closed, 2));
    server.send(signature_help_request(
        3,
        &uri,
        &auto_closed,
        "load(\"assets/jump.wav\",",
    ));
    let result = &response_with_id(server.output(), 3)["result"];
    assert_eq!(result["activeSignature"], 1);
    assert_eq!(result["activeParameter"], 1);

    let edited = source.replace("load(\"assets/jump.wav\",", "load(\"assets/jump.wav\")");
    server.send(did_change(&uri, &edited, 3));
    server.send(signature_help_request(
        4,
        &uri,
        &edited,
        "load(\"assets/jump",
    ));
    let result = &response_with_id(server.output(), 4)["result"];
    assert_eq!(result["activeSignature"], 0);
    assert_eq!(result["activeParameter"], 0);
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_returns_love_overloads_and_parameter_docs() {
    let project = TempProject::new("signature-help-love-overloads");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    let uri = project.uri_for("src/main.tua");
    let source = "love.graphics.print(\"hi\", \n";
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, project.uri()));
    server.send(did_open(&uri, source));
    server.send(signature_help_request(
        2,
        &uri,
        source,
        "love.graphics.print(\"hi\", ",
    ));
    let response = response_with_id(server.output(), 2);

    let signatures = response["result"]["signatures"]
        .as_array()
        .unwrap_or_else(|| panic!("expected checked LÖVE signatures: {response}"));
    assert_eq!(signatures.len(), 6);
    assert_eq!(
        response["result"]["signatures"][0]["label"],
        "(text: string, x: number?, y: number?, r: number?, sx: number?, sy: number?, ox: number?, oy: number?, kx: number?, ky: number?) -> ()"
    );
    assert_eq!(
        response["result"]["signatures"][2]["label"],
        "(text: string, transform: Transform) -> ()"
    );
    assert_eq!(response["result"]["activeParameter"], 1);
    assert!(
        response["result"]["signatures"][0]["documentation"]["value"]
            .as_str()
            .expect("signature documentation should be a string")
            .contains("Draws text on screen")
    );
    assert_eq!(
        response["result"]["signatures"][0]["parameters"][1]["documentation"]["value"],
        "The position to draw the object (x-axis).\n\nDefault: `0`."
    );

    let alias = "local drawText = love.graphics.print\ndrawText(\"hi\", \n";
    server.send(did_change(&uri, alias, 2));
    server.send(signature_help_request(3, &uri, alias, "drawText(\"hi\", "));
    assert_eq!(
        response_with_id(server.output(), 3)["result"],
        response_with_id(server.output(), 2)["result"]
    );

    let shadowed = "local love = { graphics = { print = function(text: string) end } }\nlove.graphics.print(\"hi\")\n";
    server.send(did_change(&uri, shadowed, 3));
    server.send(signature_help_request(
        4,
        &uri,
        shadowed,
        "love.graphics.print(",
    ));
    let signature = &response_with_id(server.output(), 4)["result"]["signatures"][0];
    assert_eq!(signature["label"], "(text: string) -> ()");
    assert!(signature["documentation"].is_null());
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn signature_help_returns_lua_and_required_module_signatures() {
    let temp = TempProject::new("signature-help-modules");
    let source = r#"local Player = require("./player")

local value = math.sin(1)
local player = Player.makePlayer(
"#;
    let player = r#"type Player = { name: string, hp: number }

---@param name string player name
---@return Player created player
local function makePlayer(name: string): Player
  return { name = name, hp = 10 }
end

return {
  makePlayer = makePlayer,
}
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/player.luau", player);

    let uri = temp.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&uri, source),
        signature_help_request(2, &uri, source, "math.sin("),
        signature_help_request(3, &uri, source, "Player.makePlayer("),
    ]);

    assert_signature_label(&output, 2, "@checked (n: number) -> number");
    assert_signature_label(&output, 3, "(name: string) -> Player");

    let lua_response = response_with_id(&output, 2);
    assert_eq!(
        lua_response["result"]["signatures"][0]["parameters"][0]["label"],
        "n: number"
    );
    assert!(lua_response["result"]["signatures"][0]["parameters"][0]["documentation"].is_null());

    let module_response = response_with_id(&output, 3);
    assert_eq!(
        module_response["result"]["signatures"][0]["parameters"][0]["documentation"]["value"],
        "player name"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn imported_signature_keeps_aliases_and_docs_after_unsaved_dependency_edits() {
    let temp = TempProject::new("signature-import-edits");
    let source = "local Player = require('player')\nlocal player = Player.makePlayer(\n";
    let provider = r#"export type Player = { name: string }
---@param name string player name
---@return Player created player
local function makePlayer(name: string): Player
  return { name = name }
end
return { makePlayer = makePlayer }
"#;
    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/main.tua", source);
    temp.write("src/player.luau", provider);
    let uri = temp.uri_for("src/main.tua");
    let provider_uri = temp.uri_for("src/player.luau");
    let edited = provider.replace("player name", "display name");
    // Dispatch each request before the next edit: the stream scheduler may
    // prioritize later didChange notifications over queued signature requests.
    let mut server = LspServer::default();
    let output: Vec<_> = vec![
        initialize_with_root(1, temp.uri_for("")),
        did_open(&uri, source),
        did_open(&provider_uri, provider),
        signature_help_request(2, &uri, source, "Player.makePlayer("),
        did_change(&provider_uri, &edited, 2),
        signature_help_request(3, &uri, source, "Player.makePlayer("),
        did_change(&provider_uri, provider, 3),
        signature_help_request(4, &uri, source, "Player.makePlayer("),
    ]
    .into_iter()
    .flat_map(|message| server.handle_message(message).unwrap_or_default())
    .collect();
    for (id, documentation) in [(2, "player name"), (3, "display name"), (4, "player name")] {
        assert_signature_label(&output, id, "(name: string) -> Player.Player");
        let response = response_with_id(&output, id);
        assert_eq!(
            response["result"]["signatures"][0]["parameters"][0]["documentation"]["value"],
            documentation
        );
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn scene3d_placement_exposes_world_methods_and_guarded_hit_fields() {
    let project = TempProject::new("scene3d-placement-signature");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n[scene3d]\nenabled = true\n",
    );
    let uri = &project.uri_for("src/main.tua");
    let source = "local world = Scene3D.world()
local camera = Scene3D.camera({ projection = 'orthographic', span = 8 })
camera:setProjectionOffset(0, 8)
local targets = Scene3D.colliders()
local point = { x = 0, y = 1, z = 0 }
local contact = targets:castSphere(point, point, 0.12)
if contact then print(contact.fraction) end
local crate = world:addBox({ center = { x = 0, y = 1, z = 0 }, size = { x = 2, y = 2, z = 2 } })
crate:setTransform({ yaw = 1 })
local body = world:addCharacter({ feet = { x = 0, y = 0, z = 0 }, height = 2, radius = 0.5 })
body:support(0)
local hit = world:raycast(camera:screenRay(0, 0), 20)
if hit then print(hit.normal.y) end
";
    project.write("src/main.tua", source);
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        completion_request(9, uri, source, "camera:"),
        completion_request(10, uri, source, "targets:"),
        completion_request(11, uri, source, "print(contact."),
        signature_help_request(12, uri, source, "targets:castSphere(point, point, "),
        completion_request(7, uri, source, "crate:"),
        completion_request(8, uri, source, "body:"),
        signature_help_request(6, uri, source, "world:addBox("),
        hover_request(5, uri, source, "Scene3D.world"),
        completion_request(2, uri, source, "world:"),
        completion_request(3, uri, source, "print(hit."),
        signature_help_request(4, uri, source, "world:raycast(camera:screenRay(0, 0), "),
    ]);
    assert_hover_contains(&output, 5, "full dimensions");
    assert_hover_contains(&output, 5, "Scene3D: Scene3D");
    let placement = &response_with_id(&output, 6)["result"]["signatures"][0]["parameters"][0];
    assert!(
        placement["documentation"]["value"]
            .as_str()
            .is_some_and(|doc| doc.contains("bounding-box center") && doc.contains("full width")),
        "{placement}"
    );
    assert!(completion_labels(&output, 7).contains(&"setTransform"));
    assert!(completion_labels(&output, 9).contains(&"setProjectionOffset"));
    let queries = completion_labels(&output, 10);
    assert!(queries.contains(&"castSphere") && queries.contains(&"castSegment"));
    let contact = completion_labels(&output, 11);
    for field in ["id", "fraction", "point"] {
        assert!(contact.contains(&field), "{contact:?}");
    }
    let sweep = &response_with_id(&output, 12)["result"];
    assert_eq!(sweep["activeParameter"], 2, "{sweep}");
    let radius = &sweep["signatures"][0]["parameters"][2]["label"];
    assert!(
        radius
            .as_str()
            .is_some_and(|label| label.contains("radius") && label.contains("number")),
        "{sweep}"
    );
    let character_methods = completion_labels(&output, 8);
    for method in ["move", "support", "shape", "tryHeight"] {
        assert!(character_methods.contains(&method), "{character_methods:?}");
    }
    let methods = completion_labels(&output, 2);
    assert!(
        [
            "addBox",
            "addRamp",
            "raycast",
            "moveCapsule",
            "addCharacter"
        ]
        .iter()
        .all(|method| methods.contains(method)),
        "{methods:?}"
    );
    let fields = completion_labels(&output, 3);
    for field in [
        "point", "normal", "inside", "instance", "distance", "layer", "owner", "sensor",
    ] {
        assert!(fields.contains(&field), "{fields:?}");
    }
    let help = &response_with_id(&output, 4)["result"];
    assert_eq!(help["activeParameter"], 1, "{help}");
    let params = help["signatures"][0]["parameters"].as_array().unwrap();
    assert_eq!(params.len(), 3, "{help}");
    assert!(params[0]["documentation"]["value"]
        .as_str()
        .unwrap()
        .contains("nonzero direction"));
    assert!(params[1]["documentation"]["value"]
        .as_str()
        .unwrap()
        .contains("Inclusive maximum distance in world units"));
    assert!(
        params[1]["label"].as_str().unwrap().ends_with("number"),
        "{help}"
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn authored_scene3d_shadow_cannot_reuse_the_bundled_documentation() {
    let project = TempProject::new("scene3d-shadow-signature");
    project.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n[scene3d]\nenabled = true\n",
    );
    let source = r#"local world = {}

function world:addBox(spec: { x: number })
  return spec.x
end

local Scene3D = { world = function() return world end }
Scene3D.world():addBox({ x = 5 })
"#;
    project.write("src/main.luau", source);
    let uri = project.uri_for("src/main.luau");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(&uri, source),
        signature_help_request(2, &uri, source, "Scene3D.world():addBox("),
    ]);
    let reply = response_with_id(&output, 2);
    let parameter = &reply["result"]["signatures"][0]["parameters"][0];
    assert_eq!(parameter["label"], "spec: { x: number }", "{reply}");
    assert!(parameter["documentation"].is_null(), "{reply}");
}
