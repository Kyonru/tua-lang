use super::*;

#[test]
fn document_symbol_returns_file_outline_tree() {
    let uri = "file:///tmp/document-symbol.luau";
    let source = r#"type Vec2 = { x: number, y: number }
type Player = { pos: Vec2, hp: number, alive: boolean? }

local player: Player = { pos = { x = 0, y = 0 }, hp = 10 }

local function damage(target: Player, amount: number): Player
  return target
end

return {
  damage = damage,
  player = player,
  ["quoted"] = player,
  [player.hp] = player,
  player,
}
"#;
    let output = run_messages(vec![did_open(uri, source), document_symbol_request(2, uri)]);
    let response = response_with_id(&output, 2);
    let symbols = response["result"]
        .as_array()
        .expect("document symbols should be an array");

    assert_eq!(
        symbol_names(symbols),
        vec!["Vec2", "Player", "player", "damage", "exports"]
    );
    assert_eq!(symbols[1]["kind"], 11);
    assert_eq!(
        symbols[1]["detail"],
        "type { pos: Vec2, hp: number, alive: boolean? }"
    );
    assert_eq!(
        symbol_names(
            symbols[1]["children"]
                .as_array()
                .expect("fields should exist")
        ),
        vec!["pos", "hp", "alive"]
    );
    assert_eq!(symbols[1]["children"][0]["kind"], 8);

    assert_eq!(symbols[2]["kind"], 13);
    assert_eq!(symbols[2]["detail"], "Player");

    assert_eq!(symbols[3]["kind"], 12);
    assert_eq!(symbols[3]["detail"], "returns Player");
    assert_eq!(
        symbol_names(
            symbols[3]["children"]
                .as_array()
                .expect("parameters should exist")
        ),
        vec!["target", "amount"]
    );
    assert_eq!(symbols[3]["children"][0]["kind"], 13);

    assert_eq!(symbols[4]["kind"], 19);
    assert_eq!(
        symbol_names(
            symbols[4]["children"]
                .as_array()
                .expect("exports should exist")
        ),
        vec!["damage", "player", "quoted"]
    );
    assert_eq!(range_text(source, &symbols[4]["selectionRange"]), "return");
    assert!(symbols[0]["range"]["start"]["line"].is_number());
    assert!(symbols[0]["selectionRange"]["start"]["character"].is_number());
    for symbol in symbols {
        assert_lsp_document_symbol_ranges_contain_selection(symbol);
    }
}
#[test]
fn document_symbol_unknown_document_returns_empty_array() {
    let uri = "file:///tmp/missing-document-symbol.luau";
    let output = run_messages(vec![document_symbol_request(2, uri)]);
    let response = response_with_id(&output, 2);

    assert_eq!(response["result"], json!([]));
}

#[test]
fn stock_luajit_document_structure_only_uses_current_parse() {
    assert_stock_luajit_document_structure(Some("source = 'src'\n"));
    #[cfg(feature = "luau-migration-spike")]
    {
        assert_stock_luajit_document_structure(Some("language = 'luau'\nsource = 'src'\n"));
        assert_stock_luajit_document_structure(None);
    }
}

fn assert_stock_luajit_document_structure(config: Option<&str>) {
    let project = TempProject::new("stock-luajit-document-structure");
    let file = if let Some(config) = config {
        project.write("workspace/tua.toml", config);
        "workspace/src/records.lua"
    } else {
        project.write("workspace/tua.toml", "language = 'luau'\n");
        "records.lua"
    };
    let source = r#"-- Authored Lua module.
-- LuaJIT integer literal.
local serial = 1ULL
local function read(record)
  return string.format("🧪%s", record.value)
end
return { read = read }
"#;
    project.write(file, source);
    let uri = project.uri_for(file);
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(
        1,
        project.uri_for("workspace"),
        false,
    ));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(cache_stats_request(2));
    server.send_without_drain(document_symbol_request(3, &uri));
    server.send_without_drain(folding_range_request(4, &uri));
    server.send_without_drain(selection_range_request(5, &uri, source, "value)"));
    server.send_without_drain(cache_stats_request(6));

    let symbols = response_with_id(server.output(), 3)["result"]
        .as_array()
        .unwrap();
    assert_eq!(symbol_names(symbols), ["read", "exports"]);
    assert_eq!(range_text(source, &symbols[0]["selectionRange"]), "read");
    assert_eq!(symbols[0]["children"][0]["name"], "record");
    assert_eq!(symbols[1]["children"][0]["name"], "read");
    let folds = response_with_id(server.output(), 4)["result"]
        .as_array()
        .unwrap();
    assert!(folds.iter().any(|fold| {
        fold["kind"] == "comment" && fold["startLine"] == 0 && fold["endLine"] == 1
    }));
    let selection = &response_with_id(server.output(), 5)["result"][0];
    let end = lsp_position_after(source, "record.value");
    assert_eq!(
        selection["range"],
        json!({"start": lsp_position_of(source, "value)"), "end": end})
    );
    assert_eq!(
        selection["parent"]["range"],
        json!({"start": lsp_position_of(source, "record.value"), "end": end})
    );
    let before = &response_with_id(server.output(), 2)["result"];
    let after = &response_with_id(server.output(), 6)["result"];
    assert_eq!(before["typeEnvironment"], after["typeEnvironment"]);
    assert_eq!(before["requireEdges"], after["requireEdges"]);
    let hits = after["parse"]["hits"].as_u64().unwrap() - before["parse"]["hits"].as_u64().unwrap();
    let misses =
        after["parse"]["misses"].as_u64().unwrap() - before["parse"]["misses"].as_u64().unwrap();
    if config.is_some() {
        assert_eq!(hits + misses, 3);
        assert!(hits >= 2);
    } else {
        assert_eq!(hits + misses, 0);
    }

    let edited = source.replace("read", "readRecord");
    server.send_without_drain(did_change(&uri, &edited, 2));
    server.send_without_drain(document_symbol_request(7, &uri));
    let symbols = response_with_id(server.output(), 7)["result"]
        .as_array()
        .unwrap();
    assert_eq!(symbol_names(symbols), ["readRecord", "exports"]);
    assert_eq!(symbols[1]["children"][0]["name"], "readRecord");
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn stock_luajit_document_links_follow_authored_require_sites_and_shadows() {
    let source = r#"local serial = 1ULL
local modules = { "🧪", require([=[shared.data]=]) }
do
  local function require(value)
    return value
  end
  require("shared.other")
end
require("./missing")
return { ready = true }
"#;
    for marker in ["", "language = 'luau'\n"] {
        let project = TempProject::new("stock-luajit-document-links");
        project.write(
            "tua.toml",
            &format!("{marker}source = 'src'\ntarget = 'love11-luajit'\n"),
        );
        project.write("src/main.lua", source);
        project.write("src/shared/data.lua", "return 1\n");
        project.write("src/shared/other.lua", "return 2\n");
        let uri = project.uri_for("src/main.lua");
        let mut server = TestServer::new();
        server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), false));
        server.send_without_drain(did_open(&uri, source));
        server.send_without_drain(document_link_request(2, &uri));

        let edited = source.replace("shared.data", "shared.other");
        server.send_without_drain(did_change(&uri, &edited, 2));
        server.send_without_drain(document_link_request(3, &uri));
        for (id, source, literal, path) in [
            (2, source, "shared.data", "src/shared/data.lua"),
            (3, edited.as_str(), "shared.other", "src/shared/other.lua"),
        ] {
            let reply = response_with_id(server.output(), id);
            let links = reply["result"]
                .as_array()
                .unwrap_or_else(|| panic!("{reply}"));
            assert_eq!(links.len(), 1, "{links:?}");
            assert_eq!(links[0]["target"], project.uri_for(path));
            assert_eq!(
                links[0]["range"],
                json!({"start": lsp_position_of(source, literal), "end": lsp_position_after(source, literal)})
            );
        }
        let replaced = format!("require = function()\n  return nil\nend\n{edited}");
        server.send_without_drain(did_change(&uri, &replaced, 3));
        server.send_without_drain(document_link_request(4, &uri));
        assert_eq!(response_with_id(server.output(), 4)["result"], json!([]));
    }
}

#[test]
#[cfg(feature = "luau-migration-spike")]
fn standalone_luajit_document_links_respect_the_single_buffer_scope() {
    let project = TempProject::new("standalone-luajit-links");
    project.write("workspace/tua.toml", "language = 'luau'\n");
    project.write("neighbor.lua", "return 7\n");
    let source =
        "local serial = 1ULL\nlocal neighbor = require('./neighbor')\nreturn serial, neighbor\n";
    let uri = project.uri_for("main.lua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(
        1,
        project.uri_for("workspace"),
        false,
    ));
    server.send_without_drain(did_open(&uri, source));
    server.send_without_drain(document_link_request(2, &uri));
    assert_eq!(response_with_id(server.output(), 2)["result"], json!([]));

    let sibling = project.uri_for("neighbor.lua");
    server.send_without_drain(did_open(&sibling, "return 7\n"));
    server.send_without_drain(document_link_request(3, &uri));
    assert_eq!(response_with_id(server.output(), 3)["result"], json!([]));
}

#[test]
fn selection_range_grows_from_identifier_to_field_chain_statement_and_block() {
    let uri = "file:///tmp/selection-range.luau";
    let source = r#"
local function update(player: Player)
  player.hp = player.hp - 1
end
"#;
    let output = run_messages(vec![
        did_open(uri, source),
        selection_range_request(2, uri, source, "hp ="),
    ]);
    let response = response_with_id(&output, 2);
    let result = response["result"]
        .as_array()
        .expect("selection ranges should be an array");
    let texts = selection_range_texts(source, &result[0]);

    assert_eq!(texts[0], "hp");
    assert_eq!(texts[1], "player.hp");
    assert!(texts.contains(&"player.hp = player.hp - 1"));
    assert!(texts
        .iter()
        .any(|text| text.contains("local function update")));
}
#[test]
fn folding_range_returns_nested_functions_and_table_constructors() {
    let uri = "file:///tmp/folding-range.luau";
    let source = r#"
local config = {
  player = {
    hp = 10,
  },
}

local function outer()
  local function inner()
    return config.player.hp
  end
end
"#;
    let output = run_messages(vec![did_open(uri, source), folding_range_request(2, uri)]);
    let response = response_with_id(&output, 2);
    let ranges = response["result"]
        .as_array()
        .expect("folding ranges should be an array");

    assert!(ranges
        .iter()
        .any(|range| { range["startLine"] == 1 && range["endLine"] == 5 }));
    assert!(ranges
        .iter()
        .any(|range| { range["startLine"] == 2 && range["endLine"] == 4 }));
    assert!(ranges
        .iter()
        .any(|range| range["startLine"] == 7 && range["endLine"] == 11));
    assert!(ranges
        .iter()
        .any(|range| range["startLine"] == 8 && range["endLine"] == 10));
}
#[test]
fn folding_range_is_stable_for_incomplete_sources() {
    let uri = "file:///tmp/incomplete-folding-range.luau";
    let source = r#"
-- docs
-- still docs
local label = "test" -- inline comment
-- unrelated
local config = {
  hp = 10,
"#;
    let output = run_messages(vec![did_open(uri, source), folding_range_request(2, uri)]);
    let response = response_with_id(&output, 2);
    let ranges = response["result"]
        .as_array()
        .expect("folding ranges should be an array");

    assert!(ranges.iter().any(|range| {
        range["kind"] == "comment" && range["startLine"] == 1 && range["endLine"] == 2
    }));
    assert_eq!(
        ranges
            .iter()
            .filter(|range| range["kind"] == "comment")
            .count(),
        1
    );
}
#[test]
fn code_lens_returns_unresolved_reference_lenses_for_exports_and_aliases() {
    let temp = TempProject::new("code-lens-unresolved");
    let player = r#"export type Player = { name: string }

local function makePlayer(name: string): Player
  return { name = name }
end

local function helper()
  return makePlayer("local")
end

return {
  makePlayer = makePlayer,
}
"#;
    let main = r#"local Player = require("player")

local made: Player.Player = Player.makePlayer("Ada")
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/player.tua", player);
    temp.write("src/main.tua", main);

    let player_uri = temp.uri_for("src/player.tua");
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        did_open(&player_uri, player),
        code_lens_request(2, &player_uri),
    ]);
    let lenses = code_lens_result(&output, 2);

    assert_eq!(code_lens_names(lenses), vec!["Player", "makePlayer"]);
    assert!(lenses.iter().all(|lens| lens.get("command").is_none()));
    assert!(lenses
        .iter()
        .all(|lens| lens["data"]["kind"] == "references"));
    assert_eq!(lenses[0]["data"]["symbolKind"], "typeAlias");
    assert_eq!(range_text(player, &lenses[0]["range"]), "Player");
    assert_eq!(lenses[1]["data"]["symbolKind"], "exportedFunction");
    assert_eq!(range_text(player, &lenses[1]["range"]), "makePlayer");
}
#[test]
fn code_lens_resolve_uses_text_document_references_result_set() {
    let temp = TempProject::new("code-lens-resolve");
    let player = r#"export type Player = { name: string }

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

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/player.tua", player);
    temp.write("src/main.tua", main);

    let player_uri = temp.uri_for("src/player.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&player_uri, player));
    server.send(code_lens_request(2, &player_uri));

    let lens = code_lens_with_name(server.output(), 2, "makePlayer");

    server.send(code_lens_resolve_request(3, lens));
    server.send(references_request(
        4,
        &player_uri,
        player,
        "makePlayer(name",
        0,
        false,
    ));

    let resolved = &response_with_id(server.output(), 3)["result"];
    let references = &response_with_id(server.output(), 4)["result"];
    let locations = &resolved["command"]["arguments"][1];
    let reference_count = references
        .as_array()
        .expect("references result should be an array")
        .len();

    assert_eq!(
        resolved["command"]["title"],
        format!("{reference_count} references")
    );
    assert_eq!(resolved["command"]["command"], "tua.hover.references");
    assert_eq!(resolved["command"]["arguments"][0]["uri"], player_uri);
    assert_eq!(locations, references);
}

#[test]
fn cancelled_code_lens_resolution_returns_no_reference_count() {
    let temp = TempProject::new("cancelled-code-lens-resolve");
    let source =
        "local function makePlayer(): number return 1 end\nreturn { makePlayer = makePlayer }\n";

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/player.tua", source);

    let uri = temp.uri_for("src/player.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(code_lens_request(2, &uri));

    let lens = code_lens_with_name(server.output(), 2, "makePlayer");
    let cancelled = std::sync::atomic::AtomicBool::new(true);
    let result = server.server.execute_request_with_cancellation(
        code_lens_resolve_request(3, lens),
        "codeLens/resolve",
        &cancelled,
    );

    assert_eq!(result["error"]["code"], -32800);
}

#[test]
fn code_lens_resolves_module_local_aliases_and_omits_non_exported_functions() {
    let temp = TempProject::new("code-lens-ambiguous");
    let player = r#"export type Player = { name: string }

local function helper(): Player
  return { name = "Ada" }
end

local cached = helper()
"#;
    let enemy = r#"type Player = { hp: number }
local enemy: Player = { hp = 10 }
"#;

    temp.write("tua.toml", "language = 'luau'\nsource = 'src'\n");
    temp.write("src/player.tua", player);
    temp.write("src/enemy.tua", enemy);

    let player_uri = temp.uri_for("src/player.tua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&player_uri, player));
    server.send(code_lens_request(2, &player_uri));
    assert_eq!(
        code_lens_names(code_lens_result(server.output(), 2)),
        vec!["Player"]
    );
    let lens = code_lens_with_name(server.output(), 2, "Player");
    server.send(code_lens_resolve_request(3, lens));
    let reply = response_with_id(server.output(), 3);
    let locations = reply["result"]["command"]["arguments"][1]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"));
    assert_eq!(locations.len(), 1, "{reply}");
    assert_eq!(locations[0]["uri"], player_uri);
    assert_eq!(range_text(player, &locations[0]["range"]), "Player");
}
