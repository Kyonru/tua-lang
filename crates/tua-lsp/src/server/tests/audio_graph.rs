use super::*;

#[test]
fn audio_graph_exposes_source_routing_and_timing_without_evaluating_dynamic_values() {
    let temp = TempProject::new("audio-workbench-graph");
    temp.write(
        "tua.toml",
        "language = 'luau'\nsource = 'src'\ntarget = 'love11-luajit'\n",
    );
    temp.write(
        "src/main.tua",
        "local audio = require('audio')\nreturn audio\n",
    );
    temp.write(
        "src/audio.tua",
        r#"local generated = love.audio.newSource('assets/computed.wav', 'static')
return audioSystem({
  buses = { master = { volume = 0.8 }, sfx = { parent = 'master', effect = 'room' } },
  effects = { room = { type = 'reverb' } },
  cues = {
    hit = { source = sound('assets/hit.wav'), bus = 'sfx', maxVoices = 4 },
    dynamic = { source = generated, volume = computeGain() },
  },
  music = { combat = { bpm = 120, signature = { 4, 4 }, loopRegion = { start = 1, finish = 2 }, layers = { drums = { source = music('assets/drums.ogg') } } } },
})
"#,
    );

    let output = run_messages(vec![
        initialize_with_root(1, temp.uri()),
        json!({"jsonrpc":"2.0","id":2,"method":"tua/audioGraph","params":null}),
    ]);
    let systems = response_with_id(&output, 2)["result"]["graph"]["systems"]
        .as_array()
        .expect("systems");
    let system = systems
        .iter()
        .find(|system| system["uri"] == temp.uri_for("src/audio.tua"))
        .expect("imported declaration");
    let cues = system["cueItems"].as_array().expect("cues");
    let hit = cues
        .iter()
        .find(|cue| cue["name"] == "hit")
        .expect("hit cue");
    assert_eq!(hit["source"]["kind"], "asset");
    assert_eq!(hit["source"]["assetPath"], "assets/hit.wav");
    assert_eq!(hit["properties"]["bus"]["value"], "sfx");
    assert_eq!(hit["properties"]["maxVoices"]["value"], "4");
    assert_eq!(hit["range"]["start"]["line"], 5);
    let dynamic = cues
        .iter()
        .find(|cue| cue["name"] == "dynamic")
        .expect("dynamic cue");
    assert_eq!(dynamic["source"]["kind"], "unknown");
    assert_eq!(dynamic["properties"]["volume"]["kind"], "dynamic");
    assert!(dynamic["properties"]["volume"]["value"].is_null());
    assert_eq!(system["sceneItems"][0]["properties"]["bpm"]["value"], "120");
    assert_eq!(
        system["sceneItems"][0]["properties"]["signature"]["kind"],
        "authoredExpression"
    );
    assert_eq!(
        system["sceneItems"][0]["properties"]["loopRegion"]["kind"],
        "authoredExpression"
    );
    assert_eq!(
        system["sceneItems"][0]["layers"][0]["source"]["assetPath"],
        "assets/drums.ogg"
    );
}

#[cfg(feature = "luau-migration-spike")]
#[test]
fn adopted_audio_graph_uses_actual_factory_and_overlay_source_ownership() {
    let project = TempProject::new("adopted-audio-workbench");
    project.write(
        "tua.toml",
        "language = \"luau\"\nsource = \"src\"\ntarget = \"love11-luajit\"\n",
    );
    project.write("src/main.tua", "return 1\n");
    project.write("src/factory.luau", "return audioSystem\n");
    let source = r#"--!strict
local make = require("./factory")
local source = love.audio.newSource
local gain = 0.8
local options = {
  buses = { ["UI:🎵"] = { volume = gain } },
  cues = {
    jump = { source = source("assets/jump.wav", "static"), bus = "UI:🎵", fadeIn = { duration = 0.25 } },
  },
  music = {
    combat = { bpm = 120, layers = { drums = { source = music("assets/drums.wav") } } },
  },
}
return make(options)
"#;
    project.write("src/graph.tua", source);
    project.write("src/shadow.luau", "local function audioSystem(options) return options end\nreturn audioSystem({ cues = { fake = {} } })\n");
    let uri = project.uri_for("src/graph.tua");
    let mut server = TestServer::new();
    server.send_without_drain(initialize_with_pull_diagnostics(1, project.uri(), true));
    server.send_without_drain(did_open(&uri, source));
    let request = |id| json!({"jsonrpc":"2.0","id":id,"method":"tua/audioGraph","params":null});
    server.send_without_drain(request(2));
    let initial = response_with_id(server.output(), 2);
    let systems = initial["result"]["graph"]["systems"]
        .as_array()
        .unwrap_or_else(|| panic!("{initial}"));
    assert_eq!(systems.len(), 1, "{initial}");
    let system = &systems[0];
    assert_eq!(system["uri"], uri);
    assert_eq!(range_text(source, &system["range"]), "make(options)");
    let bus = &system["busItems"][0];
    // The common range_text helper slices byte columns; this actual LSP
    // range must use UTF-16 code units for the astral Unicode cue key.
    let bus_range = &bus["range"];
    let bus_line = source
        .lines()
        .nth(bus_range["start"]["line"].as_u64().unwrap() as usize)
        .unwrap();
    let start = bus_line.find("\"UI:🎵\"").unwrap();
    let expected_column = bus_line[..start].encode_utf16().count() as u64;
    assert_eq!(bus_range["start"]["character"], expected_column);
    assert_eq!(
        bus_range["end"]["character"],
        expected_column + "\"UI:🎵\"".encode_utf16().count() as u64
    );
    assert_eq!(bus["properties"]["volume"]["kind"], "dynamic");
    assert!(bus["properties"]["volume"]["value"].is_null());
    let cue = &system["cueItems"][0];
    assert_eq!(cue["source"]["assetPath"], "assets/jump.wav");
    assert_eq!(cue["source"]["loader"], "love.audio.newSource");
    assert_eq!(
        range_text(source, &cue["source"]["range"]),
        "source(\"assets/jump.wav\", \"static\")"
    );
    assert_eq!(
        system["sceneItems"][0]["layers"][0]["source"]["assetPath"],
        "assets/drums.wav"
    );
    let system_id = system["id"].clone();
    let cue_id = cue["id"].clone();

    let edited = format!(
        "-- unrelated edit\n{}",
        source.replace("assets/jump.wav", "assets/jump2.wav")
    );
    server.send_without_drain(did_change(&uri, &edited, 2));
    server.send_without_drain(request(3));
    let newer = response_with_id(server.output(), 3);
    let system = &newer["result"]["graph"]["systems"][0];
    assert_eq!(system["id"], system_id, "{newer}");
    assert_eq!(system["cueItems"][0]["id"], cue_id);
    assert_eq!(
        system["cueItems"][0]["source"]["assetPath"],
        "assets/jump2.wav"
    );
    assert_eq!(
        range_text(&edited, &system["cueItems"][0]["source"]["range"]),
        "source(\"assets/jump2.wav\", \"static\")"
    );
}
