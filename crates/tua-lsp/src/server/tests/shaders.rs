use super::*;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc,
};
use tua_core::shader_validation::{
    ShaderError, ShaderValidationOutcome, ShaderValidationRequest, ShaderValidator,
};

fn shader_project_config() -> &'static str {
    "language = \"luau\"\nsource = \".\"\n"
}

struct FakeValidator(Arc<AtomicUsize>);
impl ShaderValidator for FakeValidator {
    fn validate(
        &mut self,
        requests: &[ShaderValidationRequest],
    ) -> Result<Vec<ShaderValidationOutcome>, String> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(requests
            .iter()
            .map(|request| {
                if request.source.contains("broken") {
                    ShaderValidationOutcome::Invalid(vec![ShaderError {
                        validator: "glslang",
                        raw: "ERROR: 1:2: invalid shader".into(),
                        stage: Some(tua_core::shader_validation::ShaderStage::Pixel),
                        line: Some(2),
                        message: "invalid shader".into(),
                    }])
                } else {
                    ShaderValidationOutcome::Valid
                }
            })
            .collect())
    }
}

fn run_shader_chunks(chunks: Vec<(Duration, Vec<Value>)>, calls: Arc<AtomicUsize>) -> Vec<Value> {
    let chunks = chunks
        .into_iter()
        .map(|(delay, messages)| (delay, encode_messages(messages)))
        .collect();
    let mut output = Vec::new();
    super::super::run_with_shader_validator(
        DelayedChunks::new(chunks),
        &mut output,
        Some(Box::new(FakeValidator(calls))),
    )
    .unwrap();
    read_output_messages(&output)
}

#[test]
fn shader_worker_uses_overlays_clears_errors_and_reuses_unchanged_results() {
    let temp = TempProject::new("shader-worker");
    let source = "local effect = love.graphics.newShader(\"effect.glsl\")\nprint(effect)\n";
    temp.write("tua.toml", "source = \".\"\n");
    temp.write("main.lua", source);
    temp.write("effect.glsl", "vec4 effect() {}");
    let mut initialize = initialize_with_root(1, temp.uri());
    initialize["params"]["initializationOptions"] = json!({"workspaceTrusted": true});
    let calls = Arc::new(AtomicUsize::new(0));
    let shader_uri = temp.uri_for("effect.glsl");
    let output = run_shader_chunks(
        vec![
            (
                Duration::ZERO,
                vec![
                    initialize,
                    did_open(&temp.uri_for("main.lua"), source),
                    did_open(&shader_uri, "vec4 effect() { broken }"),
                ],
            ),
            (
                Duration::from_millis(1200),
                vec![did_change(
                    &temp.uri_for("main.lua"),
                    &format!("{source}\n"),
                    2,
                )],
            ),
            (
                Duration::from_millis(900),
                vec![did_change(&shader_uri, "vec4 effect() {}", 2)],
            ),
            (
                Duration::from_millis(900),
                vec![json!({"jsonrpc":"2.0","method":"exit"})],
            ),
        ],
        calls.clone(),
    );
    let publications: Vec<_> = output
        .iter()
        .filter(|message| {
            message["method"] == "textDocument/publishDiagnostics"
                && message["params"]["uri"] == shader_uri
        })
        .collect();
    assert!(
        publications
            .iter()
            .any(|message| message["params"]["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|diagnostic| diagnostic["code"] == "TL2016")),
        "{output:?}"
    );
    let compiler = publications
        .iter()
        .flat_map(|m| m["params"]["diagnostics"].as_array().unwrap())
        .find(|d| d["code"] == "TL2016")
        .unwrap();
    assert_eq!(
        compiler["data"]["shader"]["raw"],
        "ERROR: 1:2: invalid shader"
    );
    assert_eq!(compiler["data"]["shader"]["validator"], "glslang");
    assert_eq!(compiler["data"]["shader"]["stage"], "pixel");
    assert!(publications.last().unwrap()["params"]["diagnostics"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        calls.load(Ordering::Relaxed),
        2,
        "unchanged shaders must reuse results"
    );
}

#[test]
fn untrusted_workspace_never_calls_shader_validator() {
    let temp = TempProject::new("untrusted-shaders");
    temp.write("tua.toml", shader_project_config());
    temp.write(
        "main.tua",
        "local effect = shader \"effect.glsl\"\nprint(effect)\n",
    );
    temp.write("effect.glsl", "vec4 effect() { broken }");
    let calls = Arc::new(AtomicUsize::new(0));
    run_shader_chunks(
        vec![
            (Duration::ZERO, vec![initialize_with_root(1, temp.uri())]),
            (
                Duration::from_millis(800),
                vec![json!({"jsonrpc":"2.0","method":"exit"})],
            ),
        ],
        calls.clone(),
    );
    assert_eq!(calls.load(Ordering::Relaxed), 0);
}

#[test]
fn shader_worker_closes_validator_after_each_changed_batch() {
    struct LifecycleValidator {
        active: Arc<AtomicBool>,
        starts: Arc<AtomicUsize>,
        stops: Arc<AtomicUsize>,
    }
    impl ShaderValidator for LifecycleValidator {
        fn stop(&mut self) {
            if self.active.swap(false, Ordering::SeqCst) {
                self.stops.fetch_add(1, Ordering::SeqCst);
            }
        }
        fn validate(
            &mut self,
            requests: &[ShaderValidationRequest],
        ) -> Result<Vec<ShaderValidationOutcome>, String> {
            if !requests.is_empty() {
                assert!(!self.active.swap(true, Ordering::SeqCst));
                self.starts.fetch_add(1, Ordering::SeqCst);
            }
            Ok(vec![ShaderValidationOutcome::Valid; requests.len()])
        }
    }

    let temp = TempProject::new("shader-process-lifecycle");
    temp.write("tua.toml", shader_project_config());
    let source = "local effect = shader \"effect.glsl\"\nprint(effect)\n";
    temp.write("main.tua", source);
    temp.write("effect.glsl", "vec4 effect() {}");
    let mut initialize = initialize_with_root(1, temp.uri());
    initialize["params"]["initializationOptions"] = json!({"workspaceTrusted": true});
    let active = Arc::new(AtomicBool::new(false));
    let starts = Arc::new(AtomicUsize::new(0));
    let stops = Arc::new(AtomicUsize::new(0));
    let chunks = vec![
        (
            Duration::ZERO,
            encode_messages(vec![
                initialize,
                did_open(&temp.uri_for("main.tua"), source),
                did_open(&temp.uri_for("effect.glsl"), "vec4 effect() {}"),
            ]),
        ),
        (
            Duration::from_millis(900),
            encode_messages(vec![did_change(
                &temp.uri_for("effect.glsl"),
                "vec4 effect() { return vec4(1.0); }",
                2,
            )]),
        ),
        (
            Duration::from_millis(900),
            encode_messages(vec![json!({"jsonrpc":"2.0","method":"exit"})]),
        ),
    ];
    let mut output = Vec::new();
    super::super::run_with_shader_validator(
        DelayedChunks::new(chunks),
        &mut output,
        Some(Box::new(LifecycleValidator {
            active: active.clone(),
            starts: starts.clone(),
            stops: stops.clone(),
        })),
    )
    .unwrap();
    assert_eq!(starts.load(Ordering::SeqCst), 2);
    assert_eq!(stops.load(Ordering::SeqCst), 2);
    assert!(!active.load(Ordering::SeqCst));
}

#[test]
fn hover_completes_while_shader_compilation_is_blocked() {
    use std::io::Write;
    use std::sync::mpsc;
    struct BlockingValidator {
        started: mpsc::SyncSender<()>,
        release: mpsc::Receiver<()>,
    }
    impl ShaderValidator for BlockingValidator {
        fn validate(
            &mut self,
            requests: &[ShaderValidationRequest],
        ) -> Result<Vec<ShaderValidationOutcome>, String> {
            self.started.send(()).unwrap();
            self.release
                .recv_timeout(Duration::from_secs(5))
                .map_err(|_| "hover waited for shader compilation".to_owned())?;
            Ok(vec![ShaderValidationOutcome::Valid; requests.len()])
        }
    }
    struct Input {
        current: Cursor<Vec<u8>>,
        next: Option<Vec<u8>>,
        started: mpsc::Receiver<()>,
    }
    impl Read for Input {
        fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
            if self.current.position() as usize == self.current.get_ref().len() {
                if let Some(next) = self.next.take() {
                    self.started
                        .recv_timeout(Duration::from_secs(5))
                        .expect("shader worker must start");
                    self.current = Cursor::new(next);
                }
            }
            self.current.read(bytes)
        }
    }
    struct Output {
        bytes: Vec<u8>,
        release: mpsc::SyncSender<()>,
    }
    impl Write for Output {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.bytes.extend_from_slice(bytes);
            if String::from_utf8_lossy(bytes).contains("\"id\":2") {
                let _ = self.release.try_send(());
            }
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let temp = TempProject::new("shader-latency");
    let source = "local effect = shader \"effect.glsl\"\nprint(effect)\n";
    temp.write("tua.toml", shader_project_config());
    temp.write("main.tua", source);
    temp.write("effect.glsl", "vec4 effect() {}");
    let mut initialize = initialize_with_root(1, temp.uri());
    initialize["params"]["initializationOptions"] = json!({"workspaceTrusted": true});
    let (start_tx, start_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let input = Input {
        current: Cursor::new(encode_messages(vec![
            initialize,
            did_open(&temp.uri_for("main.tua"), source),
        ])),
        next: Some(encode_messages(vec![
            json!({"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":temp.uri_for("main.tua")},"position":{"line":1,"character":7}}}),
        ])),
        started: start_rx,
    };
    let mut output = Output {
        bytes: Vec::new(),
        release: release_tx,
    };
    let started = Instant::now();
    super::super::run_with_shader_validator(
        input,
        &mut output,
        Some(Box::new(BlockingValidator {
            started: start_tx,
            release: release_rx,
        })),
    )
    .unwrap();
    let responses = read_output_messages(&output.bytes);
    assert!(response_with_id(&responses, 2).get("result").is_some());
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "hover must release the validator before its timeout"
    );
}

#[test]
fn uniform_editor_features_return_shader_locations_and_live_overlays() {
    let temp = TempProject::new("uniform-editor");
    let source =
        "local effect = shader \"effect.glsl\"\neffect:send(\"tint\", {})\neffect:send(\"\", {})\n";
    let shader = "/* comment */ extern vec4 tint;\r\n#ifdef VERTEX\r\nuniform vec4 tint;\r\n#endif\r\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 px) { return tint; }\r\n";
    temp.write("tua.toml", shader_project_config());
    temp.write("main.tua", source);
    temp.write("effect.glsl", shader);
    let uri = temp.uri_for("main.tua");
    let shader_uri = temp.uri_for("effect.glsl");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(definition_request(2, &uri, source, "tint", 1));
    let locations = response_with_id(server.output(), 2)["result"]
        .as_array()
        .unwrap();
    assert_eq!(locations.len(), 2);
    assert_eq!(locations[0]["uri"], shader_uri);
    assert_eq!(
        locations[0]["range"],
        json!({"start":{"line":0,"character":26},"end":{"line":0,"character":30}})
    );
    assert_eq!(
        locations[1]["range"]["start"],
        json!({"line":2,"character":13})
    );
    server.send(hover_request(3, &uri, source, "tint"));
    assert_hover_contains(server.output(), 3, "extern vec4 tint;");
    let hover = server
        .output()
        .iter()
        .find(|message| message["id"] == 3)
        .unwrap();
    let markdown = hover["result"]["contents"]["value"].as_str().unwrap();
    assert!(markdown.starts_with("```glsl\n"), "{markdown}");
    assert!(!markdown.contains("```tua"), "{markdown}");
    server.send(completion_request(4, &uri, source, "effect:send(\""));
    assert_completion_labels(server.output(), 4, ["tint"]);

    server.send(did_open(&shader_uri, "extern number replacement;\n"));
    server.send(completion_request(5, &uri, source, "effect:send(\""));
    assert_completion_labels(server.output(), 5, ["replacement"]);
    server.send(did_change(&shader_uri, "extern vec2 moved;\n", 2));
    server.send(completion_request(6, &uri, source, "effect:send(\""));
    assert_completion_labels(server.output(), 6, ["moved"]);
    server.send(did_close(&shader_uri));
    server.send(completion_request(7, &uri, source, "effect:send(\""));
    assert_completion_labels(server.output(), 7, ["tint"]);
}

#[test]
fn lua_shader_uniform_editor_features_share_tua_metadata() {
    let temp = TempProject::new("lua-uniform-editor");
    let source =
        "local effect = love.graphics.newShader(\"effect.glsl\")\neffect:sendColor(\"tint\", {})\n";
    temp.write("tua.toml", "source = \".\"\n");
    temp.write("main.lua", source);
    temp.write("effect.glsl", "extern vec4 tint;\n");
    let uri = temp.uri_for("main.lua");
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    server.send(did_open(&uri, source));
    server.send(hover_request(2, &uri, source, "tint"));
    assert_hover_contains(server.output(), 2, "Unread uniform");
    server.send(definition_request(3, &uri, source, "tint", 1));
    assert_eq!(
        response_with_id(server.output(), 3)["result"]["uri"],
        temp.uri_for("effect.glsl")
    );
}

#[test]
fn shader_value_diagnostics_follow_unsaved_uniform_types() {
    let temp = TempProject::new("shader-value-diagnostics");
    let source = "local effect = shader \"effect.glsl\"\neffect:send(\"tint\", 1)\n";
    temp.write("tua.toml", shader_project_config());
    temp.write("main.tua", source);
    temp.write(
        "effect.glsl",
        "extern vec4 tint;\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 px) { return tint; }\n",
    );
    let uri = temp.uri_for("main.tua");
    let shader_uri = temp.uri_for("effect.glsl");
    let mut server = TestServer::new();
    server.send(initialize_with_pull_diagnostics(1, temp.uri(), false));
    server.send(did_open(&uri, source));
    server.send(text_document_diagnostic_request(2, &uri));
    let response = response_with_id(server.output(), 2);
    let errors: Vec<_> = response["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["code"] == "TL2015")
        .collect();
    assert_eq!(errors.len(), 1, "{response}");
    assert_eq!(errors[0]["severity"], 1);
    assert_eq!(
        errors[0]["range"]["start"],
        json!({"line":1,"character":20})
    );
    server.send(did_open(&shader_uri, "extern number tint;\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 px) { return c * tint; }\n"));
    server.send(text_document_diagnostic_request(3, &uri));
    assert!(!response_with_id(server.output(), 3)["result"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "TL2015"));
}

#[test]
fn inline_shader_worker_maps_errors_and_clears_them_after_unsaved_edits() {
    let temp = TempProject::new("inline-shader-worker");
    let source = "local effect = love.graphics.newShader([[\nvec4 effect() {\nbroken\n}\n]])\nprint(effect)\n";
    temp.write("tua.toml", shader_project_config());
    temp.write("main.tua", source);
    let uri = temp.uri_for("main.tua");
    let mut initialize = initialize_with_root(1, temp.uri());
    initialize["params"]["initializationOptions"] = json!({"workspaceTrusted": true});
    let calls = Arc::new(AtomicUsize::new(0));
    let output = run_shader_chunks(
        vec![
            (Duration::ZERO, vec![initialize, did_open(&uri, source)]),
            (
                Duration::from_millis(1200),
                vec![did_change(
                    &uri,
                    &source.replace("broken", "return vec4(1.0);"),
                    2,
                )],
            ),
            (
                Duration::from_millis(1200),
                vec![json!({"jsonrpc":"2.0","method":"exit"})],
            ),
        ],
        calls.clone(),
    );
    let publications: Vec<_> = output
        .iter()
        .filter(|m| m["method"] == "textDocument/publishDiagnostics" && m["params"]["uri"] == uri)
        .collect();
    assert!(
        publications.iter().any(|m| m["params"]["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|d| d["code"] == "TL2016" && d["range"]["start"]["line"] == 2)),
        "{output:?}"
    );
    assert!(!publications.last().unwrap()["params"]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["code"] == "TL2016"));
    assert_eq!(calls.load(Ordering::Relaxed), 2);
}

#[test]
fn adopted_shader_worker_reuses_checked_import_loader_and_overlay_model() {
    let temp = TempProject::new("adopted-shader-worker");
    temp.write(
        "tua.toml",
        "language = \"luau\"\nsource = \".\"\nout = \"build\"\n",
    );
    let source = "local effect = require(\"./producer\")\nprint(effect)\n";
    temp.write("main.tua", source);
    temp.write("producer.luau", "return shader(\"effect.glsl\")\n");
    let stock = "return love.graphics.newShader(\"effect.glsl\")\n";
    temp.write("loader.lua", stock);
    temp.write("effect.glsl", "vec4 effect() {}");
    let mut initialize = initialize_with_root(1, temp.uri());
    initialize["params"]["initializationOptions"] = json!({"workspaceTrusted": true});
    let calls = Arc::new(AtomicUsize::new(0));
    let shader_uri = temp.uri_for("effect.glsl");
    let producer_uri = temp.uri_for("producer.luau");
    let stock_uri = temp.uri_for("loader.lua");
    let output = run_shader_chunks(
        vec![
            (
                Duration::ZERO,
                vec![
                    initialize,
                    did_open(&temp.uri_for("main.tua"), source),
                    did_open(&stock_uri, stock),
                    did_open(&shader_uri, "vec4 effect() { broken }"),
                ],
            ),
            (
                Duration::from_millis(1500),
                vec![did_change(
                    &temp.uri_for("main.tua"),
                    &format!("{source}\n"),
                    2,
                )],
            ),
            (
                Duration::from_millis(1000),
                vec![did_change(&shader_uri, "vec4 effect() {}", 2)],
            ),
            (
                Duration::from_millis(1200),
                vec![json!({"jsonrpc":"2.0","method":"exit"})],
            ),
        ],
        calls.clone(),
    );
    let publications = |uri: &str| {
        output
            .iter()
            .filter(|message| {
                message["method"] == "textDocument/publishDiagnostics"
                    && message["params"]["uri"] == uri
            })
            .collect::<Vec<_>>()
    };
    let shader = publications(&shader_uri);
    let producer = publications(&producer_uri);
    let has_error = |message: &&Value| {
        message["params"]["diagnostics"]
            .as_array()
            .is_some_and(|diagnostics| {
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic["code"] == "TL2016")
            })
    };
    assert!(shader.iter().any(has_error), "{output:#?}");
    assert!(
        producer.iter().any(has_error),
        "actual checked import loader span missing: {output:#?}"
    );
    assert!(
        publications(&stock_uri).iter().any(has_error),
        "authored stock Lua loader span missing: {output:#?}"
    );
    assert!(
        shader.last().unwrap()["params"]["diagnostics"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{output:#?}"
    );
    assert_eq!(
        calls.load(Ordering::Relaxed),
        2,
        "unchanged captured GLSL must reuse validator outcomes"
    );
}

#[test]
fn shader_graph_requests_require_current_overlay_versions_and_return_utf16_ranges() {
    let temp = TempProject::new("shader-graph-versions");
    temp.write("tua.toml", shader_project_config());
    let uri = temp.uri_for("wave.glsl");
    let source = "vec4 effect() { /* 🐟 */ return vec4(0.01); }\r\n";
    temp.write("wave.glsl", source);
    let request = |id, method, version, additional: Value| {
        let mut params = json!({ "textDocument": { "uri": uri }, "documentVersion": version });
        params
            .as_object_mut()
            .unwrap()
            .extend(additional.as_object().unwrap().clone());
        json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
    };
    let baseline = run_shader_chunks(
        vec![(
            Duration::ZERO,
            vec![
                initialize_with_root(1, temp.uri()),
                did_open(&uri, source),
                request(2, "tua/shaderGraph", 1, json!({"includeOperations":true})),
                request(
                    8,
                    "tua/shaderGraph",
                    1,
                    json!({"previewChain":{
                        "root":{"from":"draft-1","output":"height"},
                        "nodes":[{"id":"draft-1","operation":"screenSize"}]
                    }}),
                ),
            ],
        )],
        Arc::new(AtomicUsize::new(0)),
    );
    assert_eq!(
        response_with_id(&baseline, 8)["result"],
        json!({"documentVersion":1, "text":"love_ScreenSize.y"})
    );
    let snapshot = &response_with_id(&baseline, 2)["result"];
    let node = snapshot["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["numeric"] == true)
        .unwrap();
    assert!(node["floatOwner"].is_number());
    assert_eq!(node["socket"]["type"], "float");
    let operations = snapshot["operations"].as_array().unwrap();
    assert_eq!(snapshot["examples"]["sin"]["expression"], "sin(0.0)");
    assert_eq!(snapshot["examples"]["sin"]["result"], "0.0");
    assert!(snapshot["examples"]["sample:wave"]["expression"].is_string());
    assert_eq!(operations.len(), tua_core::shader_graph::operations().len());
    assert!(operations
        .iter()
        .any(|op| op["id"] == "sin" && op["wireInput"] == "angle"));
    assert!(operations
        .iter()
        .any(|op| op["id"] == "splitVec2" && op.get("wireInput").is_none()));
    let screen = operations
        .iter()
        .find(|op| op["id"] == "screenSize")
        .unwrap();
    assert_eq!(screen["category"], "LÖVE Inputs");
    assert_eq!(screen["love"]["symbol"], "love_ScreenSize");
    assert_eq!(screen["outputs"][2]["id"], "size");
    assert_eq!(screen["outputs"][2]["type"], "vec2");
    assert!(operations
        .iter()
        .any(|op| op["id"] == "splitVec2" && op["outputs"][1]["id"] == "y"));
    let column = source[..source.find("0.01").unwrap()]
        .encode_utf16()
        .count();
    assert_eq!(
        node["range"]["start"],
        json!({"line": 0, "character": column})
    );

    let newer = source.replace("0.01", "0.02");
    let edit = |id, version| {
        request(
            id,
            "tua/shaderGraphEdit",
            version,
            json!({"node": node["id"], "action": "replace", "text": "0.03"}),
        )
    };
    let output = run_shader_chunks(
        vec![(
            Duration::ZERO,
            vec![
                initialize_with_root(1, temp.uri()),
                did_open(&uri, source),
                did_change(&uri, &newer, 2),
                edit(3, 1),
                edit(4, 2),
                request(
                    22,
                    "tua/shaderGraphEdit",
                    2,
                    json!({"node":node["id"], "action":"extract", "text":"tuaGain"}),
                ),
                request(
                    20,
                    "tua/shaderGraphEdit",
                    2,
                    json!({"node":node["id"],"action":"insertWire","text":"cos"}),
                ),
                request(
                    21,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"node":node["id"],"action":"insertWire","text":"cos"}),
                ),
                request(
                    14,
                    "tua/shaderGraphEdit",
                    2,
                    json!({"action":"remove","selection":[node["id"]]}),
                ),
                request(
                    15,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"action":"remove","selection":[node["id"]]}),
                ),
                request(12, "tua/shaderGraph", 2, json!({"fragment":[node["id"]]})),
                request(13, "tua/shaderGraph", 1, json!({"fragment":[node["id"]]})),
                request(5, "tua/shaderGraph", 2, json!({})),
                request(
                    10,
                    "tua/shaderGraphEdit",
                    2,
                    json!({"node":node["id"],"action":"chain",
                    "chain":{"trackOrigins":true,"root":{"from":"draft-1","output":"out"},"nodes":[{"id":"draft-1","operation":"round"}]}}),
                ),
                request(
                    18,
                    "tua/shaderGraphEdit",
                    2,
                    json!({"action":"subgraph","subgraph":{"kind":"custom","name":"osc","source":"float osc(float x, out float y){y=cos(x); return sin(x);}"}}),
                ),
                request(
                    19,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"action":"subgraph","subgraph":{"kind":"custom","name":"osc","source":"float osc(float x){return x;}"}}),
                ),
                request(
                    16,
                    "tua/shaderGraphEdit",
                    2,
                    json!({"node":node["id"],"action":"parameter","parameter":{"kind":"expose","name":"gain"}}),
                ),
                request(
                    17,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"node":node["id"],"action":"parameter","parameter":{"kind":"set","values":["1.0"]}}),
                ),
                request(
                    11,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"node":node["id"],"action":"chain"}),
                ),
                request(
                    6,
                    "tua/shaderGraphEdit",
                    2,
                    json!({"node":node["id"], "action":"insert", "text":"sin"}),
                ),
                request(
                    7,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"node":node["id"], "action":"extract", "text":"tuaGain"}),
                ),
                request(
                    8,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"node":node["id"], "action":"connectDraft", "operation":"sin", "value":"0.5"}),
                ),
                request(
                    9,
                    "tua/shaderGraphEdit",
                    2,
                    json!({"node":node["id"], "action":"connectDraft", "operation":"sin", "value":"0.5"}),
                ),
            ],
        )],
        Arc::new(AtomicUsize::new(0)),
    );
    assert_eq!(
        response_with_id(&output, 6)["result"]["newText"],
        "sin(0.02)"
    );
    assert_eq!(
        response_with_id(&output, 10)["result"]["newText"],
        "floor(0.0 + 0.5)"
    );
    assert_eq!(
        response_with_id(&output, 10)["result"]["draftRanges"],
        json!([{"index":0, "range":{"start":{"line":0,"character":0},"end":{"line":0,"character":16}}}])
    );
    assert!(response_with_id(&output, 18)["result"]["newText"]
        .as_str()
        .unwrap()
        .contains("out float y"));
    assert_eq!(response_with_id(&output, 19)["error"]["code"], -32801);
    assert_eq!(
        response_with_id(&output, 20)["result"]["newText"],
        "cos(0.02)"
    );
    assert_eq!(response_with_id(&output, 21)["error"]["code"], -32801);
    assert!(response_with_id(&output, 16)["result"]["newText"]
        .as_str()
        .unwrap()
        .contains("extern number gain;"));
    assert_eq!(response_with_id(&output, 17)["error"]["code"], -32801);
    assert!(response_with_id(&output, 5)["result"]["controls"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["ty"] == "float"));
    assert_eq!(response_with_id(&output, 11)["error"]["code"], -32801);
    assert_eq!(
        response_with_id(&output, 12)["result"]["fragment"][0]["values"]["value"],
        "0.02"
    );
    assert_eq!(response_with_id(&output, 13)["error"]["code"], -32801);
    assert_eq!(response_with_id(&output, 14)["result"]["newText"], "0.0");
    assert_eq!(response_with_id(&output, 15)["error"]["code"], -32801);
    assert!(response_with_id(&output, 5)["result"]
        .get("operations")
        .is_none());
    assert_eq!(response_with_id(&output, 7)["error"]["code"], -32801);
    assert_eq!(
        response_with_id(&output, 22)["result"]["extractedRanges"],
        json!([{"id":node["id"], "kind":"parameter_declaration", "range":{"start":{"line":0,"character":14},"end":{"line":0,"character":25}}}])
    );
    assert_eq!(response_with_id(&output, 8)["error"]["code"], -32801);
    assert_eq!(
        response_with_id(&output, 9)["result"]["newText"],
        "sin(0.5)"
    );
    assert_eq!(response_with_id(&output, 3)["error"]["code"], -32801);
    let patch = &response_with_id(&output, 4)["result"];
    assert_eq!(patch["documentVersion"], 2);
    assert_eq!(patch["oldText"], "0.02");
    assert_eq!(patch["newText"], "0.03");
    assert_eq!(patch["preserveSlots"], true);
    assert_eq!(response_with_id(&output, 5)["result"]["documentVersion"], 2);
    assert_eq!(
        std::fs::read_to_string(temp.path.join("wave.glsl")).unwrap(),
        source
    );
}

#[test]
fn shader_graph_reference_navigation_resolves_checked_tua_and_luau_literals() {
    let temp = TempProject::new("shader-graph-navigation");
    temp.write("tua.toml", "language = \"luau\"\nsource = \"src\"\n");
    let source =
        "local referenced = love.graphics.newShader(\"assets/wave.glsl\")\nreturn referenced\n";
    temp.write("src/entry.tua", source);
    temp.write("src/entry_luau.luau", source);
    temp.write(
        "src/assets/wave.glsl",
        include_str!("../../../../../examples/features/src/assets/wave.glsl"),
    );
    let mut server = TestServer::new();
    server.send(initialize_with_root(1, temp.uri()));
    for (id, relative) in [(2, "src/entry.tua"), (3, "src/entry_luau.luau")] {
        let uri = temp.uri_for(relative);
        server.send(did_open(&uri, source));
        server.send(definition_request(id, &uri, source, "assets/wave.glsl", 3));
        let result = response_with_id(server.output(), id);
        assert_eq!(
            result["result"]["uri"],
            temp.uri_for("src/assets/wave.glsl"),
            "{result}"
        );
    }
}

// M13 contract: the snapshot describes stage wires, and every stage edit is a
// previewed patch against the current version with readable refusals.
#[test]
fn shader_graph_stage_wire_actions_return_previews_and_readable_refusals() {
    let temp = TempProject::new("shader-graph-stage-wires");
    temp.write("tua.toml", shader_project_config());
    let linked = include_str!("../../../../../examples/features/src/assets/stage-link.glsl")
        .replace("#ifdef VERTEX", "varying vec2 meshUV;\n#ifdef VERTEX")
        .replace(
            "    return transform * pos;",
            "    meshUV = gradient;\n    return transform * pos;",
        )
        .replace("vec2 band = uv;", "vec2 band = meshUV;");
    let pixel_only =
        "vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)\n{\n    return color;\n}\n";
    let uri = temp.uri_for("stage.glsl");
    let pixel_uri = temp.uri_for("pixel.glsl");
    temp.write("stage.glsl", &linked);
    temp.write("pixel.glsl", pixel_only);
    let request = |id, uri: &str, method, version, additional: Value| {
        let mut params = json!({ "textDocument": { "uri": uri }, "documentVersion": version });
        params
            .as_object_mut()
            .unwrap()
            .extend(additional.as_object().unwrap().clone());
        json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
    };
    let manage = |id, version, varying: Value| {
        request(
            id,
            &uri,
            "tua/shaderGraphEdit",
            version,
            json!({"action": "manageVarying", "varying": varying}),
        )
    };
    let snapshot = run_shader_chunks(
        vec![(
            Duration::ZERO,
            vec![
                initialize_with_root(1, temp.uri()),
                did_open(&uri, &linked),
                did_open(&pixel_uri, pixel_only),
                request(2, &uri, "tua/shaderGraph", 1, json!({})),
                request(3, &pixel_uri, "tua/shaderGraph", 1, json!({})),
                request(
                    4,
                    &pixel_uri,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"action": "addVertexStage"}),
                ),
                request(
                    5,
                    &uri,
                    "tua/shaderGraphEdit",
                    1,
                    json!({"action": "addVertexStage"}),
                ),
            ],
        )],
        Arc::new(AtomicUsize::new(0)),
    );
    let graph = &response_with_id(&snapshot, 2)["result"];
    assert_eq!(graph["canAddVertex"], false);
    let row = graph["varyings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "meshUV")
        .expect("meshUV varying");
    assert_eq!(row["types"], json!(["vec2"]));
    assert_eq!(row["expression"], "gradient");
    assert!(row["route"].is_array(), "{row}");
    let read = &graph["nodes"][row["reads"][0].as_u64().unwrap() as usize];
    let sources = graph["stageLink"]["sources"].as_array().unwrap();
    for ty in ["float", "vec2", "vec3", "vec4"] {
        assert!(sources.iter().any(|s| s["ty"] == ty), "offer a {ty} source");
    }
    assert_eq!(
        response_with_id(&snapshot, 3)["result"]["canAddVertex"],
        true
    );
    let added = &response_with_id(&snapshot, 4)["result"];
    assert!(added["newText"]
        .as_str()
        .unwrap()
        .contains("vec4 position(mat4 transform, vec4 pos)"));
    assert_eq!(
        added["stageChanges"]["after"],
        "Existing effect() unchanged"
    );
    assert_eq!(
        response_with_id(&snapshot, 5)["error"]["message"],
        "This shader already defines a position stage."
    );

    let output = run_shader_chunks(
        vec![(
            Duration::ZERO,
            vec![
                initialize_with_root(1, temp.uri()),
                did_open(&uri, &linked),
                manage(
                    10,
                    1,
                    json!({"kind": "rename", "varying": "meshUV", "name": "sharedUV"}),
                ),
                manage(
                    11,
                    1,
                    json!({"kind": "rename", "varying": "meshUV", "name": "band"}),
                ),
                manage(
                    12,
                    1,
                    json!({"kind": "replaceRead", "varying": "meshUV", "read": read["id"], "text": "uv"}),
                ),
                manage(
                    13,
                    1,
                    json!({"kind": "replaceRead", "varying": "meshUV", "read": read["id"], "text": "0.5"}),
                ),
                manage(14, 1, json!({"kind": "remove", "varying": "meshUV"})),
                manage(
                    15,
                    1,
                    json!({"kind": "changeProducer", "varying": "meshUV", "from": "pos.xy"}),
                ),
                manage(16, 1, json!({"kind": "rename", "varying": "meshUV"})),
                manage(17, 1, json!({"kind": "explode", "varying": "meshUV"})),
                manage(
                    18,
                    0,
                    json!({"kind": "rename", "varying": "meshUV", "name": "late"}),
                ),
            ],
        )],
        Arc::new(AtomicUsize::new(0)),
    );
    let renamed = &response_with_id(&output, 10)["result"];
    assert_eq!(renamed["documentVersion"], 1);
    assert_eq!(
        renamed["stageChanges"]["declaration"],
        "varying vec2 meshUV; → varying vec2 sharedUV;"
    );
    assert!(!renamed["newText"].as_str().unwrap().contains("meshUV"));
    assert_eq!(
        response_with_id(&output, 11)["error"]["message"],
        "Choose an unused, non-reserved GLSL identifier without shadowing."
    );
    assert_eq!(response_with_id(&output, 12)["result"]["newText"], "uv");
    assert_eq!(
        response_with_id(&output, 13)["error"]["message"],
        "Enter a float literal, a constructor or a visible name of exactly the varying type."
    );
    assert_eq!(
        response_with_id(&output, 14)["error"]["message"],
        "Pixel reads still use this varying. Replace or remove each read before removing it."
    );
    assert_eq!(response_with_id(&output, 15)["result"]["newText"], "pos.xy");
    for id in [16, 17] {
        assert_eq!(
            response_with_id(&output, id)["error"],
            json!({"code": -32602, "message": "Expected a typed varying edit."})
        );
    }
    assert_eq!(response_with_id(&output, 18)["error"]["code"], -32801);
    assert_eq!(
        std::fs::read_to_string(temp.path.join("stage.glsl")).unwrap(),
        linked,
        "previews never write the file"
    );
}

// M14A contract: a probe is a read-only view of the current version that
// paints any previewable value through one LÖVE-wrapped GLES program.
#[test]
fn shader_graph_names_the_directive_that_keeps_connections_in_glsl() {
    let temp = TempProject::new("shader-graph-lock");
    temp.write("tua.toml", shader_project_config());
    let body = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 px) { return vec4(uv, 0.5, 1.0); }\n";
    let snapshot = |source: String| {
        let uri = temp.uri_for("locked.glsl");
        temp.write("locked.glsl", &source);
        let output = run_shader_chunks(
            vec![(
                Duration::ZERO,
                vec![
                    initialize_with_root(1, temp.uri()),
                    did_open(&uri, &source),
                    json!({"jsonrpc": "2.0", "id": 2, "method": "tua/shaderGraph",
                        "params": {"textDocument": {"uri": uri}, "documentVersion": 1}}),
                ],
            )],
            Arc::new(AtomicUsize::new(0)),
        );
        let reply = output.iter().find(|m| m["id"] == json!(2)).unwrap();
        reply["result"].clone()
    };
    assert_eq!(
        snapshot(format!(
            "// see #7\n#define GLOW c.r += 0.1 // glow\n{}",
            body.replace("{ return", "{ GLOW; return")
        ))["sourceWires"],
        json!({"line": 2, "directive": "#define GLOW c.r += 0.1 // glow", "reason": "contains a statement"})
    );
    // A condition around whole statements leaves them editable.
    let glow = body.replace("{ return", "{\n#ifdef GLOW\nc.r += 0.1;\n#endif\nreturn");
    assert_eq!(snapshot(glow)["sourceWires"], Value::Null);
    assert_eq!(
        snapshot(format!("/* see #7 */\n{body}"))["sourceWires"],
        Value::Null
    );
    // A number macro is a value: its uses name the definition that a control edits.
    let graph = snapshot(format!(
        "#define PI 3.14 // pi\n{}",
        body.replace("0.5", "PI")
    ));
    assert_eq!(graph["sourceWires"], Value::Null);
    let nodes = graph["nodes"].as_array().unwrap();
    let uses: Vec<_> = (0..nodes.len())
        .filter(|&i| nodes[i]["constant"] == json!(0))
        .collect();
    assert_eq!(uses.len(), 1);
    assert_eq!(nodes[uses[0]]["socket"]["type"], json!("float"));
    let control = &graph["controls"][0];
    assert_eq!(control["uses"], json!(uses));
    let value = control["node"].as_u64().unwrap() as usize;
    assert_eq!(nodes[value]["parent"], json!(0));
    assert_eq!(nodes[value]["range"]["end"]["character"], json!(15));
    // A function macro names its inputs, and marks the ones it repeats.
    let graph = snapshot(format!(
        "#define SQUARE(v) ((v) * (v))\n#define MIDDLE vec2(0.5, 0.5)\n{}",
        body.replace("0.5", "SQUARE(0.5)")
    ));
    assert_eq!(graph["sourceWires"], Value::Null);
    let nodes = graph["nodes"].as_array().unwrap();
    let define = |kind: &str| nodes.iter().find(|n| n["kind"] == kind).unwrap();
    assert_eq!(define("preproc_def")["macroType"], json!("vec2"));
    assert_eq!(define("preproc_function_def")["parameters"], json!(["v"]));
    let call = nodes
        .iter()
        .find(|n| n["kind"] == "function_call" && n["macroInvocation"] == true)
        .unwrap();
    assert_eq!(call["parameters"], json!(["v"]));
    assert_eq!(call["socket"]["type"], json!("float"));
    let sealed = nodes.iter().filter(|n| n["sealed"] == true);
    assert_eq!(sealed.count(), 1);
}

#[test]
fn shader_graph_probe_returns_love_wrapped_units_with_selectors_by_node_id() {
    let temp = TempProject::new("shader-graph-probe");
    temp.write("tua.toml", shader_project_config());
    let source = include_str!("../../../../../examples/features/src/assets/wave.glsl");
    let uri = temp.uri_for("wave.glsl");
    temp.write("wave.glsl", source);
    let request = |id, version, additional: Value| {
        let mut params = json!({ "textDocument": { "uri": uri }, "documentVersion": version });
        params
            .as_object_mut()
            .unwrap()
            .extend(additional.as_object().unwrap().clone());
        json!({"jsonrpc": "2.0", "id": id, "method": "tua/shaderGraph", "params": params})
    };
    let literals = tua_core::shader_graph::shader_graph(source, None).unwrap();
    let amplitude = &literals
        .nodes
        .iter()
        .find(|n| &source[n.bytes.clone()] == "0.01")
        .unwrap()
        .id;
    let output = run_shader_chunks(
        vec![(
            Duration::ZERO,
            vec![
                initialize_with_root(1, temp.uri()),
                did_open(&uri, source),
                request(2, 1, json!({})),
                request(3, 1, json!({"probe": {}})),
                request(4, 1, json!({"probe": {"nodes": 7}})),
                request(5, 0, json!({"probe": {}})),
                request(6, 1, json!({"probe": {"nodes": [], "tune": [amplitude]}})),
            ],
        )],
        Arc::new(AtomicUsize::new(0)),
    );
    let graph = &response_with_id(&output, 2)["result"];
    let sine = graph["nodes"]
        .as_array()
        .unwrap()
        .iter()
        // `uv.x += sin(uv.y * 20.0 + time) * 0.01;` on line 6.
        .find(|n| {
            n["kind"] == "function_call"
                && n["range"]["start"] == json!({"line": 5, "character": 12})
        })
        .expect("sine card");
    let probe = &response_with_id(&output, 3)["result"];
    assert_eq!(probe["documentVersion"], 1);
    assert_eq!(probe["language"], "glsl1");
    assert!(probe["pixel"]
        .as_str()
        .unwrap()
        .starts_with("#version 100\n#define PIXEL PIXEL"));
    assert!(probe["vertex"]
        .as_str()
        .unwrap()
        .contains("return clipSpaceFromLocal * localPosition;"));
    for unit in ["pixel", "vertex"] {
        assert!(probe["desktop"][unit]
            .as_str()
            .unwrap()
            .starts_with("#version 300 es\n#define LOVE_GLSL1_ON_GLSL3 1\n"));
    }
    let selector = probe["selectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["node"] == sine["id"])
        .expect("selector keyed by the card's node id");
    assert_eq!(selector["type"], "float");
    assert_eq!(selector["branch"], false);
    assert!(probe["pixel"].as_str().unwrap().contains(&format!(
        "if (tuaProbe == {}) return tuaProbe_paint(tuaProbe_raw(sin(uv.y * 20.0 + time)));",
        selector["index"]
    )));
    assert_eq!(
        probe["inputs"],
        json!([{"node": probe["inputs"][0]["node"], "name": "time", "type": "float", "external": true, "default": null, "divides": null}])
    );
    assert_eq!(
        response_with_id(&output, 4)["error"],
        json!({"code": -32602, "message": "Expected typed preview probe options."})
    );
    assert_eq!(response_with_id(&output, 5)["error"]["code"], -32801);
    // A literal being dragged becomes a uniform; plain probes keep constants.
    assert_eq!(probe["literals"], json!([]));
    let tuned = &response_with_id(&output, 6)["result"];
    let [literal] = tuned["literals"].as_array().unwrap().as_slice() else {
        panic!("one tuned literal");
    };
    assert_eq!(literal["node"], json!(amplitude));
    assert_eq!(literal["name"], "tuaProbeK0");
    assert!((literal["value"].as_f64().unwrap() - 0.01).abs() < 1e-6);
    assert!(tuned["pixel"].as_str().unwrap().contains("* (tuaProbeK0);"));
    assert_eq!(
        std::fs::read_to_string(temp.path.join("wave.glsl")).unwrap(),
        source
    );
}

#[test]
fn shader_graph_sends_list_literal_values_from_game_modules() {
    let temp = TempProject::new("shader-graph-sends");
    temp.write("tua.toml", shader_project_config());
    let source = include_str!("../../../../../examples/features/src/assets/wave.glsl");
    let uri = temp.uri_for("wave.glsl");
    temp.write("wave.glsl", source);
    temp.write(
        "main.luau",
        "local wave = shader \"wave.glsl\"\nwave:send(\"time\", 0.25)\nwave:send(\"time\", os.clock())\n",
    );
    let request = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tua/shaderGraph",
        "params": { "textDocument": { "uri": uri }, "documentVersion": 1, "sends": true },
    });
    let output = run_shader_chunks(
        vec![(
            Duration::ZERO,
            vec![
                initialize_with_root(1, temp.uri()),
                did_open(&uri, source),
                request,
            ],
        )],
        Arc::new(AtomicUsize::new(0)),
    );
    let result = &response_with_id(&output, 2)["result"];
    assert_eq!(result["documentVersion"], 1);
    assert_eq!(
        result["sends"],
        json!([
            {"name": "time", "value": 0.25, "color": false, "site": "main.luau:2"},
            {"name": "time", "value": null, "color": false, "site": "main.luau:3"},
        ])
    );
    assert_eq!(
        std::fs::read_to_string(temp.path.join("wave.glsl")).unwrap(),
        source
    );
}
