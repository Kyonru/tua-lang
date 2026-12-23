use super::*;

#[test]
fn collision_typed_layers_owners_and_member_completion() {
    let project = TempProject::new("collision-types");
    let source = r#"type Layer = "player" | "wall" | "sensor"
type Owner = { name: string }
local options: CollisionOptions<Layer, Owner> = { layers = { "player", "wall", "sensor" } }
local world = Collision.new(options)
local collider = world:add({ x = 0, y = 0, width = 10, height = 10, layer = "wall", owner = { name = "test" } })
local ownerName = collider.owner.name
local character = world:character(collider, { speed = 50, jumpSpeed = 40, gravity = 100 })
character:step(0.1, 0)
local grounded = character.grounded
world:move(collider, 100, 20, { layers = { "typo" } })
local numeric: CollisionOptions<number, Owner> = { layers = { 1 } }
local invalid = Collision.new(numeric)
"#;
    project.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"lua51\"\n",
    );
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(completion_request(2, &uri, source, "world:"));
    server.send_without_drain(completion_request(3, &uri, source, "collider.owner."));
    server.send_without_drain(completion_request(4, &uri, source, "layer = \""));
    server.send_without_drain(completion_request(7, &uri, source, "character:"));
    server.send_without_drain(completion_request(8, &uri, source, "character."));
    server.send_without_drain(json!({
        "jsonrpc":"2.0", "id": 5, "method":"textDocument/hover",
        "params": {"textDocument":{"uri":uri}, "position":lsp_position_after(source,"local ownerNa")}
    }));
    server.send_without_drain(text_document_diagnostic_request(6, &uri));

    for (id, expected) in [
        (
            2,
            &[
                "add",
                "move",
                "movePlatform",
                "character",
                "queryRect",
                "queryPoint",
                "querySegment",
                "sensorEvents",
                "remove",
            ][..],
        ),
        (3, &["name"][..]),
        (4, &["wall", "player", "sensor"][..]),
        (7, &["step"][..]),
        (
            8,
            &[
                "grounded",
                "ground",
                "velocityY",
                "hitCeiling",
                "wallNormalX",
            ][..],
        ),
    ] {
        let response = response_with_id(server.output(), id);
        let items = response["result"]["items"].as_array().unwrap();
        for name in expected {
            assert!(
                items.iter().any(|item| {
                    item["label"]
                        .as_str()
                        .is_some_and(|label| label.trim_matches('"') == *name)
                }),
                "{response}"
            );
        }
    }
    let hover = response_with_id(server.output(), 5);
    assert!(
        hover["result"]["contents"]["value"]
            .as_str()
            .is_some_and(|value| value.contains("string")),
        "{hover}"
    );
    let diagnostics = document_diagnostic_items(server.output(), 6);
    assert_eq!(
        diagnostics
            .iter()
            .filter(|item| item["code"] == "TL1100")
            .count(),
        2,
        "{diagnostics:?}"
    );
}

#[test]
fn physics_world_exposes_native_fixture_and_typed_contact_members() {
    let project = TempProject::new("physics-types");
    let source = r#"type Layer = "actor" | "ground"
type Owner = { label: string }
local options: PhysicsOptions<Layer, Owner> = { layers = { "actor", "ground" } }
local physics = Physics.new(options)
local body = love.physics.newBody(physics.native, 0, 0, "dynamic")
local fixture = love.physics.newFixture(body, love.physics.newCircleShape(10))
local actor = physics:register(fixture, { layer = "actor", owner = { label = "courier" } })
for _, event in ipairs(physics:step(1/120)) do
  local label = event.a.owner.label
end
physics:register(fixture, { layer = "typo", owner = {label = "invalid"} })
local invalid = Physics.new({ layers = { "actor", 2 } })
"#;
    project.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\nout = \"build\"\ntarget = \"love11-luajit\"\n",
    );
    project.write("src/main.tua", source);
    let uri = project.uri_for("src/main.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), false));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(completion_request(2, &uri, source, "physics:"));
    server.send_without_drain(completion_request(3, &uri, source, "event.a.owner."));
    server.send_without_drain(text_document_diagnostic_request(4, &uri));
    for (id, expected) in [
        (
            2,
            &["register", "step", "defer", "destroyBody", "close"][..],
        ),
        (3, &["label"][..]),
    ] {
        let response = response_with_id(server.output(), id);
        let items = response["result"]["items"].as_array().unwrap();
        for name in expected {
            assert!(
                items.iter().any(|item| item["label"] == *name),
                "{response}"
            );
        }
    }
    let diagnostics = document_diagnostic_items(server.output(), 4);
    assert_eq!(
        diagnostics
            .iter()
            .filter(|item| item["code"] == "TL1100")
            .count(),
        2,
        "{diagnostics:?}"
    );
}
