use super::*;

#[test]
#[cfg(feature = "luau-migration-spike")]
fn semantic_tokens_preserve_authored_luacats_coordinates() {
    let project = TempProject::new("stock-luacats-semantic-tokens");
    let source = r#"---@class Actor
---@field armor number
local Actor = { armor = 7 }

---@deprecated Use the current helper.
---@param value number
local function identity(value)
  return value
end

local decoy = "---@class Fake"
--[[---@class AlsoFake]]
print(decoy)
return { Actor = Actor, amount = identity(7) }
"#;
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/main.lua", source);
    let uri = &project.uri_for("src/main.lua");

    for workspace in [None, Some(project.uri())] {
        let mut server = TestServer::new();
        if let Some(workspace) = workspace {
            server.send(initialize_with_pull_diagnostics(1, workspace, false));
        }
        server.send(did_open(uri, source));
        server.send(semantic_tokens_request(2, uri));
        server.send(semantic_tokens_range_request(
            3,
            uri,
            lsp_position_of(source, "---@param"),
            lsp_position_of(source, "local decoy"),
        ));

        let full = response_with_id(server.output(), 2);
        assert!(full.get("error").is_none(), "{full}");
        let tokens = decoded_semantic_tokens(source, full);
        assert_semantic_token(&tokens, "Actor", 0, true);
        assert_semantic_token(&tokens, "armor", 4, true);
        assert_semantic_token(&tokens, "number", 0, false);
        assert_semantic_token(&tokens, "identity", 1, true);
        assert_semantic_token(&tokens, "identity", 1, false);
        assert_eq!(
            tokens
                .iter()
                .filter(|token| token.text == "identity" && token.deprecated)
                .map(|token| token.declaration)
                .collect::<Vec<_>>(),
            [true, false]
        );
        assert_semantic_token(&tokens, "value", 3, true);
        assert_semantic_token(&tokens, "value", 3, false);
        assert_eq!(
            tokens.iter().filter(|token| token.text == "@class").count(),
            1
        );
        assert!(tokens
            .iter()
            .any(|token| token.text == "print" && token.token_type == 1 && token.default_library));

        let range_tokens = decoded_semantic_tokens(source, response_with_id(server.output(), 3));
        assert_semantic_token(&range_tokens, "@param", 12, false);
        assert_semantic_token(&range_tokens, "identity", 1, true);
        assert!(!range_tokens.iter().any(|token| token.text == "Actor"));
        let first_id = semantic_tokens_result_id(&full["result"]);
        let first_data = semantic_token_data(&full["result"]);

        let edited = source.replace("identity", "advance");
        server.send(did_change(uri, &edited, 2));
        server.send(semantic_tokens_delta_request(4, uri, &first_id));
        server.send(semantic_tokens_request(5, uri));
        let delta = response_with_id(server.output(), 4);
        assert!(delta.get("error").is_none(), "{delta}");
        let next_full = response_with_id(server.output(), 5);
        assert_eq!(
            apply_semantic_token_edits(first_data, semantic_token_edits(&delta["result"])),
            semantic_token_data(&next_full["result"])
        );
        let edited_tokens = decoded_semantic_tokens(&edited, next_full);
        assert_semantic_token(&edited_tokens, "advance", 1, true);
        assert!(!edited_tokens.iter().any(|token| token.text == "identity"));
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn semantic_tokens_return_encoded_token_classes() {
    let project = TempProject::new("native-semantic-token-classes");
    let source = r#"---@class Player playable character
---@field armor number
---@deprecated Use CurrentState.
type PlayerState = {
  read maxHp: number,
  hp: number,
  name: string,
  stats: { position: { x: number } },
}

local Prototype = {}

function Prototype:heal()
end

local function makePlayer()
  local state: PlayerState = {
    maxHp = 10,
    hp = 10,
    name = "Ada",
    stats = { position = { x = 0 } },
  }
  return setmetatable(state, { __index = Prototype })
end

type Player = typeof(makePlayer())

local function damage(player: Player, amount: number): Player
  player.hp -= amount
  player:heal()
  return player
end

local hero = makePlayer()
local x = hero.stats.position.x
damage(hero, 10)
missing(hero)
local systems = require("systems.player")
local old: systems.LegacySettings = { enabled = true }
local misleading = "---@deprecated"
return { makePlayer = makePlayer, systems, old, x, misleading }
"#;
    project.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    project.write("src/main.tua", source);
    project.write(
        "src/systems/player.luau",
        "---@deprecated Use Settings.\nexport type LegacySettings = { enabled: boolean }\nreturn {}\n",
    );
    let uri = &project.uri_for("src/main.tua");
    let output = run_messages(vec![
        initialize_with_pull_diagnostics(1, project.uri(), false),
        did_open(uri, source),
        semantic_tokens_request(2, uri),
    ]);
    let response = response_with_id(&output, 2);
    let tokens = decoded_semantic_tokens(source, response);

    assert_semantic_token(&tokens, "Player", 0, true);
    assert_semantic_token(&tokens, "makePlayer", 1, true);
    assert_semantic_token(&tokens, "hero", 2, true);
    assert_semantic_token(&tokens, "stats", 4, false);
    assert_semantic_token(&tokens, "position", 4, false);
    assert_semantic_token(&tokens, "x", 4, false);
    assert_semantic_token(&tokens, "player", 3, true);
    assert_semantic_token(&tokens, "hp", 4, true);
    assert_semantic_token(&tokens, "number", 0, false);
    assert_semantic_token(&tokens, "missing", 2, false);
    assert_semantic_token(&tokens, "require", 1, false);
    assert_semantic_token(&tokens, "systems.player", 9, false);
    assert_semantic_token(&tokens, "heal", 5, true);
    assert_semantic_token(&tokens, "heal", 5, false);
    assert_semantic_token(&tokens, "@class", 12, false);
    assert_semantic_token(&tokens, "@field", 12, false);
    assert_semantic_token(&tokens, "@deprecated", 12, false);
    assert!(tokens
        .iter()
        .any(|token| token.text == "damage" && token.token_type == 1 && !token.declaration));
    assert!(tokens
        .iter()
        .any(|token| token.text == "require" && token.default_library));
    assert!(tokens
        .iter()
        .any(|token| token.text == "maxHp" && token.token_type == 4 && token.readonly));
    let deprecated_aliases = tokens
        .iter()
        .filter(|token| token.deprecated && token.token_type == 0)
        .map(|token| (token.text, token.declaration))
        .collect::<Vec<_>>();
    assert_eq!(
        deprecated_aliases,
        [
            ("PlayerState", true),
            ("PlayerState", false),
            ("LegacySettings", false)
        ]
    );
    assert_eq!(
        tokens
            .iter()
            .filter(|token| token.text == "@deprecated")
            .count(),
        1,
        "annotation-like text inside a string should not be a semantic token"
    );
    assert!(tokens
        .iter()
        .any(|token| token.text == "@deprecated" && token.token_type == 12 && token.deprecated));
    assert!(tokens
        .iter()
        .any(|token| token.text == "hp" && token.token_type == 4 && token.modification));
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn semantic_tokens_classify_structural_types_and_colon_methods() {
    let uri = "file:///tmp/semantic-structural-contract.luau";
    let source = r#"type Updatable = {
  update: (Updatable, number) -> (),
}

local Particle = {}

function Particle:update(dt: number)
  print(dt)
end

local function tick(value: Updatable)
  value:update(0.1)
end

tick(Particle)
"#;
    let output = run_messages(vec![did_open(uri, source), semantic_tokens_request(2, uri)]);
    let response = response_with_id(&output, 2);
    let tokens = decoded_semantic_tokens(source, response);

    assert_semantic_token(&tokens, "Updatable", 0, true);
    assert_semantic_token(&tokens, "Updatable", 0, false);
    assert_semantic_token(&tokens, "update", 4, true);
    assert_semantic_token(&tokens, "update", 5, true);
    assert_semantic_token(&tokens, "update", 5, false);
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn semantic_tokens_range_filters_to_requested_span() {
    let uri = "file:///tmp/semantic-token-range.luau";
    let source = r#"type Player = {
  hp: number,
}

local function makePlayer(): Player
  return { hp = 10 }
end

local function damage(player: Player, amount: number): Player
  player.hp -= amount
  player:heal()
  return player
end

local MAX_HP = 10
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        semantic_tokens_range_request(
            2,
            uri,
            lsp_position_of(source, "local function damage"),
            lsp_position_of(source, "local MAX_HP"),
        ),
    ]);
    let response = response_with_id(&output, 2);
    let tokens = decoded_semantic_tokens(source, response);

    assert_semantic_token(&tokens, "damage", 1, true);
    assert_semantic_token(&tokens, "player", 3, true);
    assert_semantic_token(&tokens, "hp", 4, false);
    assert!(!tokens.iter().any(|token| token.text == "makePlayer"));
    assert!(!tokens.iter().any(|token| token.text == "MAX_HP"));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn semantic_tokens_delta_returns_edits_matching_next_full_result() {
    let uri = "file:///tmp/semantic-token-delta.luau";
    let before = r#"type Player = { hp: number }

local player: Player = { hp = 10 }
player.hp = player.hp - 1
"#;
    let after = r#"type Player = { hp: number }

local player: Player = { hp = 10 }
local damage: number = 1
player.hp = player.hp - damage
"#;
    let mut server = TestServer::new();

    server.send(did_open(uri, before));
    server.send(semantic_tokens_request(2, uri));

    let first = &response_with_id(server.output(), 2)["result"];
    let first_result_id = semantic_tokens_result_id(first);
    let first_data = semantic_token_data(first);

    server.send(did_change(uri, after, 2));
    server.send(semantic_tokens_delta_request(3, uri, &first_result_id));
    server.send(semantic_tokens_request(4, uri));

    let delta = &response_with_id(server.output(), 3)["result"];
    let next_full = &response_with_id(server.output(), 4)["result"];
    let patched_data = apply_semantic_token_edits(first_data, semantic_token_edits(delta));

    assert_ne!(delta["resultId"], first_result_id);
    assert_eq!(patched_data, semantic_token_data(next_full));
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn semantic_tokens_delta_falls_back_to_full_for_unknown_result_id() {
    let uri = "file:///tmp/semantic-token-delta-fallback.luau";
    let source = r#"type Player = { hp: number }

local player: Player = { hp = 10 }
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        semantic_tokens_delta_request(2, uri, "missing-result"),
    ]);
    let response = &response_with_id(&output, 2)["result"];

    assert!(response["resultId"].is_string());
    assert!(response["data"]
        .as_array()
        .is_some_and(|data| !data.is_empty()));
    assert!(response.get("edits").is_none());
}
#[test]
#[cfg(feature = "luau-migration-spike")]
fn semantic_tokens_keep_checked_names_during_parser_recovery() {
    let uri = "file:///tmp/semantic-invalid.luau";
    let source = r#"type Player = {
  hp: number,
}

local player: Player = { hp = 10 }

local function damage(target: Player, amount: number)
  target.hp -= amount
end

damage(player, 1)
"#;
    let incomplete = source.replace(
        "\n\nlocal function damage",
        "\nlocal _unfinished = player.\nlocal function damage",
    );
    let mut server = TestServer::new();
    server.send(did_open(uri, source));
    server.send(semantic_tokens_request(2, uri));
    server.send(did_change(uri, &incomplete, 2));
    server.send(semantic_tokens_request(3, uri));

    for (id, text) in [(2, source), (3, incomplete.as_str())] {
        let response = response_with_id(server.output(), id);
        let tokens = decoded_semantic_tokens(text, response);
        assert_semantic_token(&tokens, "Player", 0, true);
        assert_semantic_token(&tokens, "hp", 4, false);
        assert_semantic_token(&tokens, "number", 0, false);
        assert_semantic_token(&tokens, "player", 2, true);
        assert_semantic_token(&tokens, "damage", 1, true);
        assert!(tokens.iter().all(|token| token.text != "%error-id%"));
    }
}
#[test]
fn semantic_tokens_unknown_document_returns_empty_data() {
    let uri = "file:///tmp/missing-semantic-tokens.tua";
    let mut server = TestServer::new();
    server.send(semantic_tokens_request(2, uri));
    let response = response_with_id(server.output(), 2);
    assert_eq!(response["result"], json!({ "data": [] }));

    let uri = "file:///tmp/unrelated-semantic-tokens.txt";
    let source = "local value = 7\n";
    let mut open = did_open(uri, source);
    open["params"]["textDocument"]["languageId"] = json!("plaintext");
    server.send(open);
    server.send(semantic_tokens_request(3, uri));
    let result = &response_with_id(server.output(), 3)["result"];
    assert_eq!(result["data"], json!([]));
    let previous = semantic_tokens_result_id(result);

    server.send(semantic_tokens_delta_request(4, uri, &previous));
    server.send(semantic_tokens_range_request(
        5,
        uri,
        json!({"line": 0, "character": 0}),
        json!({"line": 1, "character": 0}),
    ));
    let delta = &response_with_id(server.output(), 4)["result"];
    assert_eq!(delta["edits"], json!([]));
    assert_ne!(semantic_tokens_result_id(delta), previous);
    assert_eq!(
        response_with_id(server.output(), 5)["result"],
        json!({ "data": [] })
    );
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn property_chain_modifiers_are_encoded_in_full_and_range_results() {
    let uri = "file:///tmp/property-chain-colors.luau";
    let source = "local x = target.width.a.a.c.b\n";
    let output = run_messages(vec![
        did_open(uri, source),
        semantic_tokens_request(2, uri),
        semantic_tokens_range_request(
            3,
            uri,
            json!({"line": 0, "character": 0}),
            json!({"line": 1, "character": 0}),
        ),
    ]);
    for id in [2, 3] {
        let response = response_with_id(&output, id);
        let data = response["result"]["data"].as_array().unwrap();
        let bits = data
            .chunks(5)
            .filter(|t| t[3] == 4)
            .map(|t| t[4].as_u64().unwrap() & 480)
            .collect::<Vec<_>>();
        assert_eq!(bits, vec![32, 64, 128, 256, 32]);
    }
}
