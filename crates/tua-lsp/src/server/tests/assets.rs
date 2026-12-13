use super::*;

#[test]
fn asset_inventory_returns_grouped_usage_references_and_unused_diagnostics() {
    let temp = TempProject::new("asset-inventory");
    let main = r#"local player = image "assets/player.png"
"#;
    let ui = r#"local portrait = love.graphics.newImage("assets/player.png")
"#;

    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = '.'\ntarget = 'love11-luajit'\n",
    );
    temp.write("main.tua", main);
    temp.write("ui.lua", ui);
    temp.write("assets/player.png", "");
    temp.write("assets/unused.wav", "");

    let mut diagnostics_only = asset_inventory_request(3);
    diagnostics_only["params"] = json!({ "diagnosticsOnly": true });
    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        asset_inventory_request(2),
        diagnostics_only,
    ]);
    let result = &response_with_id(&output, 2)["result"];
    let inventory = &result["inventory"];
    let assets = inventory["assets"]
        .as_array()
        .expect("assets should be an array");
    let player = assets
        .iter()
        .find(|asset| asset["path"] == "assets/player.png")
        .expect("used image should be included");
    let unused = assets
        .iter()
        .find(|asset| asset["path"] == "assets/unused.wav")
        .expect("unused sound should be included");
    let diagnostics = inventory["diagnostics"]
        .as_array()
        .expect("diagnostics should be an array");

    assert!(result["analysisRevision"].as_u64().is_some());
    assert_eq!(player["category"], "image");
    assert_eq!(player["usageCount"], 2);
    assert_eq!(
        player["references"]
            .as_array()
            .expect("references should be an array")
            .len(),
        2
    );
    assert_eq!(unused["category"], "audio");
    assert_eq!(unused["usageCount"], 0);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0]["uri"], temp.uri_for("assets/unused.wav"));
    assert_eq!(diagnostics[0]["diagnostic"]["code"], "TL2009");
    assert_eq!(diagnostics[0]["diagnostic"]["severity"], 4);
    let compact = &response_with_id(&output, 3)["result"]["inventory"];
    assert_eq!(compact["assets"], json!([]));
    assert_eq!(compact["diagnostics"], inventory["diagnostics"]);
}

#[test]
fn asset_inventory_excludes_configured_output_copies() {
    for output_directory in ["build", "dist/game"] {
        let temp = TempProject::new("asset-inventory-output");
        temp.write(
            "tua.toml",
            &format!("language = 'luau'\nsource = '.'\nout = '{output_directory}'\n"),
        );
        temp.write("main.tua", "local player = image \"assets/player.png\"\n");
        temp.write("assets/player.png", "");
        temp.write("assets/build/kept.png", "");
        temp.write(&format!("{output_directory}/assets/player.png"), "");
        temp.write(&format!("{output_directory}/assets/generated.png"), "");
        temp.write(&format!("{output_directory}-art/kept.png"), "");

        let output = run_messages(vec![
            initialize_with_root(1, temp.uri()),
            asset_inventory_request(2),
        ]);
        let inventory = &response_with_id(&output, 2)["result"]["inventory"];
        let assets = inventory["assets"].as_array().unwrap();
        assert_eq!(assets.len(), 3, "{output_directory}: {assets:?}");
        let player = assets
            .iter()
            .find(|asset| asset["path"] == "assets/player.png")
            .unwrap();
        assert_eq!(player["usageCount"], 1);
        assert!(assets
            .iter()
            .any(|asset| asset["path"] == "assets/build/kept.png"));
        assert!(assets
            .iter()
            .any(|asset| asset["path"] == format!("{output_directory}-art/kept.png")));
        assert_eq!(inventory["diagnostics"].as_array().unwrap().len(), 2);
    }
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn stock_asset_inventory_follows_luajit_sources_and_current_overlays() {
    let temp = TempProject::new("stock-asset-inventory");
    let raw = r#"local variant = 1ULL
local image = --[[🕹]] love.graphics.newImage("assets/used.png")
local function unrelated(love)
    love.graphics.newImage("assets/unused.png")
end
"#;
    let uri = temp.uri_for("main.lua");
    temp.write("tua.toml", "source = '.'\ntarget = 'love11-luajit'\n");
    temp.write("main.lua", raw);
    temp.write("assets/used.png", "");
    temp.write("assets/unused.png", "");

    let mut server = TestServer::new();
    for message in [
        initialize_with_root(1, temp.uri()),
        asset_inventory_request(2),
        did_open(&uri, raw),
        did_change(&uri, "local image = love.graphics.newImage(", 2),
        asset_inventory_request(3),
        did_change(
            &uri,
            &raw.replace("assets/used.png", "assets/unused.png"),
            3,
        ),
        asset_inventory_request(4),
    ] {
        server.send(message);
    }
    let output = server.output();
    let disk = &response_with_id(&output, 2)["result"]["inventory"];
    let pending = &response_with_id(&output, 3)["result"]["inventory"];
    let edited = &response_with_id(&output, 4)["result"]["inventory"];
    assert_eq!(disk["assets"][0]["path"], "assets/unused.png");
    assert_eq!(disk["assets"][0]["usageCount"], 0);
    assert_eq!(disk["assets"][1]["path"], "assets/used.png");
    assert_eq!(disk["assets"][1]["usageCount"], 1);
    let prefix = raw
        .lines()
        .nth(1)
        .unwrap()
        .split("\"assets")
        .next()
        .unwrap();
    assert_eq!(
        disk["assets"][1]["references"][0],
        json!({
            "uri": uri,
            "range": {
                "start": { "line": 1, "character": prefix.encode_utf16().count() },
                "end": { "line": 1, "character": prefix.encode_utf16().count() + "\"assets/used.png\"".len() }
            },
            "loaderKind": "image"
        })
    );
    assert_eq!(disk["diagnostics"].as_array().unwrap().len(), 1);
    assert_eq!(pending["diagnostics"], json!([]));
    assert_eq!(edited["assets"][0]["usageCount"], 1);
    assert_eq!(edited["assets"][1]["usageCount"], 0);
    assert_eq!(
        edited["diagnostics"][0]["uri"],
        temp.uri_for("assets/used.png")
    );
}
