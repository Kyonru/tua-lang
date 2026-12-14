use super::*;

#[test]
fn object_pool_graph_returns_lifecycle_operations_and_insights() {
    let temp = TempProject::new("object-pool-graph-inspection");

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write(
        "src/main.tua",
        r#"type Bullet = { active: boolean }

local bullets = objectPool({
  create = function(): Bullet
    return { active = false }
  end,
})

local leaked = bullets:acquire()
local released = bullets:acquire()
bullets:release(released)
"#,
    );

    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        object_pool_graph_request(2),
    ]);
    let result = &response_with_id(&output, 2)["result"];
    let graph = &result["graph"];
    let pools = graph["pools"].as_array().expect("pools should be an array");
    let operations = graph["operations"]
        .as_array()
        .expect("operations should be an array");
    let insights = graph["insights"]
        .as_array()
        .expect("insights should be an array");

    assert!(result["analysisRevision"].as_u64().is_some());
    assert_eq!(pools.len(), 1);
    assert_eq!(pools[0]["name"], "bullets");
    assert_eq!(pools[0]["itemType"], "Bullet");
    assert_eq!(pools[0]["uri"], temp.uri_for("src/main.tua"));
    assert!(pools[0]["range"]["start"]["line"].as_u64().is_some());

    assert_eq!(operations.len(), 3);
    assert_eq!(operations[0]["kind"], "acquire");
    assert_eq!(operations[0]["itemName"], "leaked");
    assert_eq!(operations[1]["kind"], "acquire");
    assert_eq!(operations[1]["itemName"], "released");
    assert_eq!(operations[2]["kind"], "release");
    assert_eq!(operations[2]["itemName"], "released");
    assert_eq!(operations[0]["poolId"], pools[0]["id"]);

    assert_eq!(insights.len(), 1);
    assert_eq!(insights[0]["kind"], "unreleasedAcquire");
    assert_eq!(insights[0]["itemName"], "leaked");
    assert_eq!(insights[0]["poolId"], pools[0]["id"]);
    assert_eq!(insights[0]["acquireOperationId"], operations[0]["id"]);
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn stock_workspace_game_graphs_follow_current_lua_sources() {
    for marker in ["", "language = 'luau'\n"] {
        let project = TempProject::new("stock-workspace-game-graphs");
        project.write(
            "tua.toml",
            &format!("{marker}source = 'src'\ntarget = 'love11-luajit'\n"),
        );
        let source = r#"local objectPool = require("tuaobjectpool")
local ECS = require("tuaecs")
local audioSystem = require("tuaaudio")
local signal = require("tuasignal")

local bullets = objectPool({
  create = function()
    return { active = false }
  end,
})
local bullet = bullets:acquire()
bullet.active = true
bullets:release(bullet)

local Position = ECS.component("Position", { x = "number" })
local world = ECS.world()
local step = ECS.system(world, { Position }, function(_, position, dt)
  position.x = position.x + dt
end)

local events = signal()
events:emit("projectile.ready", true)

local audio = audioSystem({
  buses = { master = { volume = 1 } },
  cues = { pulse = { source = love.audio.newSource("pulse.wav", "static"), bus = "master" } },
})

return { bullets = bullets, step = step, events = events, audio = audio }
"#;
        project.write("src/main.lua", source);
        let uri = project.uri_for("src/main.lua");
        let mut server = TestServer::new();
        server.send(initialize_with_pull_diagnostics(1, project.uri(), false));
        server.send(did_open(&uri, source));
        server.send(object_pool_graph_request(2));
        server.send(ecs_graph_request(3));
        server.send(json!({"jsonrpc": "2.0", "id": 4, "method": "tua/audioGraph", "params": null}));
        server.send(signal_graph_request(5));

        let pools = &response_with_id(server.output(), 2)["result"]["graph"];
        assert_eq!(pools["pools"][0]["uri"], uri);
        assert_eq!(pools["pools"][0]["name"], "bullets");
        assert_eq!(pools["operations"][1]["kind"], "release");
        let ecs = &response_with_id(server.output(), 3)["result"]["graph"];
        assert_eq!(ecs["systems"][0]["name"], "step");
        assert_eq!(ecs["systems"][0]["components"][0]["access"], "readWrite");
        let audio = &response_with_id(server.output(), 4)["result"]["graph"];
        assert_eq!(audio["systems"][0]["cueItems"][0]["name"], "pulse");
        let event = &response_with_id(server.output(), 5)["result"]["events"][0];
        assert_eq!(event["name"], "projectile.ready");
        assert_eq!(event["busUri"], uri);
        assert_eq!(event["calls"][0]["role"], "emit");

        let edited = source.replace("bullets", "projectiles");
        server.send(did_change(&uri, &edited, 2));
        server.send(object_pool_graph_request(6));
        let updated = &response_with_id(server.output(), 6)["result"]["graph"];
        assert_eq!(updated["pools"][0]["name"], "projectiles");
        assert_eq!(
            updated["pools"][0]["id"],
            updated["operations"][1]["poolId"]
        );
    }
}
