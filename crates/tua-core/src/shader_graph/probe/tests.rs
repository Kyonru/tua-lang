use super::*;
use crate::shader_graph::shader_graph;

const WAVE: &str = include_str!("../../../../../examples/features/src/assets/wave.glsl");
const STAGE_LINK: &str =
    include_str!("../../../../../examples/features/src/assets/stage-link.glsl");

/// A folder of its own for each run: tests run side by side, and LÖVE waits on
/// its error screen forever when its game folder disappears.
fn run_dir(kind: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static RUNS: AtomicUsize = AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("tua-probe-{kind}-{}-{run}", std::process::id()))
}

fn all(source: &str) -> (ShaderGraph, Probe) {
    let graph = shader_graph(source, None).unwrap();
    let probe = probe(source, &graph, &ProbeOptions::default()).unwrap();
    (graph, probe)
}

fn selector<'a>(
    graph: &ShaderGraph,
    probe: &'a Probe,
    source: &str,
    label: &str,
) -> Option<&'a Selector> {
    probe
        .selectors
        .iter()
        .find(|s| &source[graph.nodes[s.node].bytes.clone()] == label)
}

#[test]
fn wave_probes_keep_lines_and_paint_each_value_where_it_runs() {
    let (graph, probe) = all(WAVE);
    assert_eq!(probe.language, "glsl1");
    assert_eq!(
        probe.source.lines().count(),
        WAVE.lines().count(),
        "instrumentation adds no lines"
    );
    for (a, b) in probe.source.lines().zip(WAVE.lines()) {
        if !b.contains("effect(")
            && !b.contains("return")
            && !b.contains("uv.x +=")
            && !b.contains("vec2 uv")
            && !b.trim().starts_with('{')
        {
            assert_eq!(a, b, "unrelated lines are untouched");
        }
    }
    let sine = selector(&graph, &probe, WAVE, "sin(uv.y * 20.0 + time)").unwrap();
    assert_eq!(sine.ty, "float");
    assert!(!sine.branch && !sine.in_loop);
    // The value is evaluated on the line of its statement, before it runs.
    let line = probe
        .source
        .lines()
        .find(|l| l.contains("uv.x +="))
        .unwrap();
    let probe_at = line
        .find(&format!(
            "if (tuaProbe == {}) return tuaProbe_paint(tuaProbe_raw(sin(uv.y * 20.0 + time)));",
            sine.index
        ))
        .unwrap();
    assert!(probe_at < line.find("uv.x +=").unwrap(), "{line}");
    let local = selector(&graph, &probe, WAVE, "vec2 uv = texture_coords;").unwrap();
    assert!(probe.source.contains(&format!(
        "vec2 uv = texture_coords;if (tuaProbe == {}) return tuaProbe_paint(tuaProbe_raw(uv));",
        local.index
    )));
    let texture = selector(&graph, &probe, WAVE, "Image texture").unwrap();
    assert!(probe
        .source
        .contains("return tuaProbe_paint(tuaProbe_raw(texture));"));
    assert_eq!(texture.ty, "Image");
    // The write target of `uv.x +=` is not a value to preview.
    assert!(selector(&graph, &probe, WAVE, "uv.x").is_none());
    // The uniform is a runtime input and previewable on entry.
    assert_eq!(probe.inputs.len(), 1);
    assert_eq!(
        (
            probe.inputs[0].name.as_str(),
            probe.inputs[0].ty,
            probe.inputs[0].external
        ),
        ("time", "float", true)
    );
    assert!(probe
        .source
        .contains("return tuaProbe_paint(tuaProbe_raw(time));"));
    // Every return falls back to the no-value pattern while a probe is
    // selected, and passes the finished color through for display modes.
    assert!(probe.source.contains(
        "if (tuaProbe >= 0) return tuaProbe_shown(); return tuaProbe_final( Texel(texture, uv) * color); }"
    ));
    assert!(probe.pixel.starts_with("#version 100\n#define PIXEL PIXEL"));
    assert!(probe.pixel.ends_with(&probe.source));
    assert!(probe
        .vertex
        .starts_with("#version 100\n#define VERTEX VERTEX"));
    assert!(probe
        .vertex
        .contains("return clipSpaceFromLocal * localPosition;"));
}

#[test]
fn identical_values_in_one_statement_share_a_selector() {
    let source =
        "vec4 effect(vec4 c, Image t, vec2 uv, vec2 s) { float a = uv.x + uv.x; return vec4(a); }";
    let (graph, probe) = all(source);
    let reads: Vec<_> = probe
        .selectors
        .iter()
        .filter(|s| &source[graph.nodes[s.node].bytes.clone()] == "uv.x")
        .collect();
    assert_eq!(reads.len(), 2);
    assert_eq!(reads[0].index, reads[1].index);
    assert_eq!(probe.source.matches("tuaProbe_raw(uv.x)").count(), 1);
}

#[test]
fn branches_and_loops_are_labeled_and_fall_through() {
    let source = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 s)\n{\n    float a = 0.0;\n    if (uv.x > 0.5) {\n        a = sin(uv.y);\n    }\n    for (int i = 0; i < 3; i++) {\n        a += cos(uv.x);\n    }\n    if (a > 1.0) return vec4(1.0);\n    return vec4(a);\n}\n";
    let (graph, probe) = all(source);
    let sine = selector(&graph, &probe, source, "sin(uv.y)").unwrap();
    assert!(sine.branch && !sine.in_loop);
    let cosine = selector(&graph, &probe, source, "cos(uv.x)").unwrap();
    assert!(cosine.branch && cosine.in_loop);
    let first = selector(&graph, &probe, source, "float a = 0.0;").unwrap();
    assert!(!first.branch && !first.in_loop);
    // The unbraced return becomes a block, so the fallback cannot escape the if.
    assert!(probe
        .source
        .contains("if (a > 1.0) { if (tuaProbe >= 0) return tuaProbe_shown(); return tuaProbe_final( vec4(1.0)); }"));
    assert_eq!(probe.source.lines().count(), source.lines().count());
}

#[test]
fn side_effects_shared_declarations_and_comments_are_refused() {
    let source = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 s)\n{\n    float a = 0.0, b = uv.x * 2.0;\n    float d = (a = 2.0) + 1.0;\n    float e = uv.y // trailing\n        * 3.0;\n    return vec4(a + b + d + e);\n}\n";
    let (graph, probe) = all(source);
    let reason = |label: &str| {
        probe
            .refusals
            .iter()
            .find(|r| &source[graph.nodes[r.node].bytes.clone()] == label)
            .map(|r| r.reason)
    };
    assert_eq!(
        reason("float a = 0.0, b = uv.x * 2.0;"),
        Some(SHARED_DECLARATION)
    );
    assert_eq!(reason("uv.x * 2.0"), Some(SHARED_DECLARATION));
    // Values containing assignments are never copied into a probe.
    assert!(!probe.source.contains("tuaProbe_show((a = 2.0)"));
    assert!(probe.refusals.iter().any(|r| r.reason == COMMENT));
    assert!(selector(&graph, &probe, source, "uv.x * 2.0").is_none());
}

#[test]
fn requested_nodes_limit_instrumentation_to_their_stage() {
    let graph = shader_graph(STAGE_LINK, None).unwrap();
    let id = |label: &str| {
        graph
            .nodes
            .iter()
            .find(|n| &STAGE_LINK[n.bytes.clone()] == label)
            .unwrap()
            .id
            .clone()
    };
    let options = ProbeOptions {
        nodes: Some(vec![id("vec2 band = uv;"), id("gradient.y")]),
        ..ProbeOptions::default()
    };
    let probe = probe(STAGE_LINK, &graph, &options).unwrap();
    let stages: Vec<_> = probe.selectors.iter().map(|s| s.stage).collect();
    assert_eq!(stages, ["vertex", "pixel"], "only the requested values");
    assert!(probe.refusals.is_empty());
    assert_eq!(probe.source.matches("tuaProbe_take(").count(), 1);
    assert_eq!(probe.source.matches("if (tuaProbe == ").count(), 1);
    // A two-stage shader keeps its authored vertex stage.
    assert!(probe.vertex.contains("vec2 gradient = VertexTexCoord.xy"));
}

#[test]
fn vertex_values_reach_the_pixel_stage_unpainted() {
    let graph = shader_graph(STAGE_LINK, None).unwrap();
    let probe = probe(STAGE_LINK, &graph, &all_nodes(&graph)).unwrap();
    let height = selector(&graph, &probe, STAGE_LINK, "float height = gradient.y;").unwrap();
    assert_eq!((height.stage, height.helper), ("vertex", None));
    let index = height.index;
    assert!(probe.source.contains(&format!(
        "tuaProbe_take({index}, true, tuaProbe_raw(height)); "
    )));
    assert!(probe.source.contains(
        "vec4 tuaProbe_result =  transform * pos; tuaProbe_pass(); return tuaProbe_result; }"
    ));
    assert!(probe
        .source
        .contains("if (tuaProbeStage > 0) return tuaProbe_stageColor(); "));
    assert_eq!(probe.source.lines().count(), STAGE_LINK.lines().count());
    // A probe of "every value" stays within effect().
    let (_, plain) = all(STAGE_LINK);
    assert!(plain.selectors.iter().all(|s| s.stage == "pixel"));
    // Pixel-only shaders carry no stage plumbing.
    let (_, wave) = all(WAVE);
    assert!(!wave.source.contains("tuaProbeStage") && !wave.pixel.contains("tuaProbeStage"));
}

#[test]
fn several_position_functions_explain_why() {
    let source = STAGE_LINK.replace(
        "#ifdef PIXEL",
        "#ifdef VERTEX\nvec4 position(mat4 transform, vec4 pos)\n{\n    float other = 1.0;\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL",
    );
    let graph = shader_graph(&source, None).unwrap();
    let probe = probe(&source, &graph, &all_nodes(&graph)).unwrap();
    assert!(probe.selectors.iter().all(|s| s.stage == "pixel"));
    let other = graph
        .nodes
        .iter()
        .position(|n| &source[n.bytes.clone()] == "float other = 1.0;")
        .unwrap();
    let refusal = probe.refusals.iter().find(|r| r.node == other).unwrap();
    assert_eq!(refusal.reason, POSITIONS);
}

#[test]
fn shaders_without_a_previewable_effect_explain_why() {
    let reserved = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 s) { float tuaProbeX = 1.0; return vec4(tuaProbeX); }";
    let helpers = "float half(float x) { return x * 0.5; }";
    let wrong = "vec4 effect(vec4 color, vec2 uv) { return color; }";
    for (source, reason) in [
        (reserved, RESERVED),
        (helpers, NO_PIXEL),
        (wrong, SIGNATURE),
    ] {
        let graph = shader_graph(source, None).unwrap();
        assert_eq!(
            probe(source, &graph, &ProbeOptions::default()).err(),
            Some(reason),
            "{source}"
        );
    }
    let included =
        "#include \"common.glsl\"\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 s) { return c; }\n";
    let graph = shader_graph(included, None).unwrap();
    assert_eq!(
        probe(included, &graph, &ProbeOptions::default()).err(),
        Some(INCLUDES)
    );
    let broken = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 s) { return vec4(";
    let graph = shader_graph(broken, None).unwrap();
    assert_eq!(
        probe(broken, &graph, &ProbeOptions::default()).err(),
        Some(INCOMPLETE)
    );
}

#[test]
fn glsl3_shaders_use_the_es3_preamble() {
    let source = "#pragma language glsl3\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 s) { return vec4(uv, 0.0, 1.0); }\n";
    let (_, probe) = all(source);
    assert_eq!(probe.language, "glsl3");
    assert!(probe.pixel.starts_with("#version 300 es"));
    assert!(probe.vertex.starts_with("#version 300 es"));
}

fn fixtures() -> Vec<(&'static str, &'static str)> {
    macro_rules! asset {
        ($name:literal) => {
            (
                $name,
                include_str!(concat!(
                    "../../../../../examples/features/src/assets/",
                    $name
                )),
            )
        };
    }
    vec![
        asset!("astronaut.glsl"),
        asset!("bloom.glsl"),
        asset!("color-layers.glsl"),
        asset!("color-tiles.glsl"),
        asset!("controls.glsl"),
        asset!("eclipse.glsl"),
        asset!("love-inputs.glsl"),
        asset!("preset-layers.glsl"),
        asset!("screen-print.glsl"),
        asset!("selection.glsl"),
        asset!("solid.glsl"),
        asset!("sprite-sheet.glsl"),
        asset!("stage-link.glsl"),
        asset!("subgraphs.glsl"),
        asset!("typed-wires.glsl"),
        asset!("wave-preset.glsl"),
        asset!("wave-subgraph.glsl"),
        asset!("wave.glsl"),
    ]
}

#[test]
fn every_example_shader_produces_a_probe_or_a_reason() {
    for (name, source) in fixtures() {
        let graph = shader_graph(source, None).unwrap();
        match probe(source, &graph, &ProbeOptions::default()) {
            Ok(probe) => {
                assert!(!probe.selectors.is_empty(), "{name} has previewable values");
                assert_eq!(
                    probe.source.lines().count(),
                    source.lines().count(),
                    "{name} keeps lines"
                );
            }
            Err(reason) => panic!("{name}: {reason}"),
        }
    }
}

/// Compile every probe unit exactly as WebGL would see it. Opt-in because it
/// needs `glslangValidator` (or `TUA_GLSLANG`).
#[test]
#[ignore = "requires glslangValidator"]
fn example_probes_compile_as_gles_units() {
    use std::{env, fs, process::Command};
    let glslang = env::var_os("TUA_GLSLANG").unwrap_or_else(|| "glslangValidator".into());
    let dir = run_dir("glslang");
    fs::create_dir_all(&dir).unwrap();
    let mut failures = Vec::new();
    let mut captured = 0;
    for (name, source) in fixtures().into_iter().chain([
        ("shared", SHARED),
        ("directives", DIRECTIVES),
        ("desktop", DESKTOP),
        ("writes", WRITES),
        ("canvases", CANVASES),
        ("vertex-only", VERTEX_ONLY),
    ]) {
        let graph = shader_graph(source, None).unwrap();
        // Every effect() value at once, then every node, helpers included.
        let ids: Vec<String> = graph.nodes.iter().map(|n| n.id.clone()).collect();
        let requests = std::iter::once(ProbeOptions::default()).chain(ids.chunks(200).map(|ids| {
            ProbeOptions {
                nodes: Some(ids.to_vec()),
                ..Default::default()
            }
        }));
        for (part, options) in requests.enumerate() {
            let probe = probe(source, &graph, &options).unwrap();
            captured += probe
                .selectors
                .iter()
                .filter(|s| s.helper.is_some())
                .count();
            let desktop = probe.desktop.as_ref().unwrap();
            for (stage, unit) in [
                ("frag", &probe.pixel),
                ("vert", &probe.vertex),
                ("desktop.frag", &desktop.pixel),
                ("desktop.vert", &desktop.vertex),
            ] {
                // Only desktop LÖVE accepts this shader.
                if name == "desktop" && !stage.starts_with("desktop") {
                    continue;
                }
                let path = dir.join(format!("{name}-{part}.{stage}"));
                fs::write(&path, unit).unwrap();
                let output = Command::new(&glslang).arg(&path).output().unwrap();
                if !output.status.success() {
                    failures.push(format!(
                        "{name} {part} {stage}: {}",
                        String::from_utf8_lossy(&output.stdout)
                    ));
                }
            }
        }
    }
    fs::remove_dir_all(&dir).unwrap();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(captured > 100, "{captured} helper values");
}

/// Render probes in stock LÖVE and compare painted values with the values
/// computed directly. Opt-in because it starts a graphics session.
#[test]
#[ignore = "requires stock LÖVE and a graphics session"]
fn probes_paint_the_values_love_computes() {
    use std::{env, fs, process::Command};
    let source = "extern number time;\nvec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen)\n{\n    float wave = sin(uv.y * 20.0 + time);\n    vec2 shifted = uv + vec2(0.25, -0.125);\n    vec3 tint = vec3(uv.x, 0.5, 1.0 - uv.y);\n    if (uv.x > 0.5) {\n        tint = vec3(1.0, 0.0, 0.0);\n    }\n    return vec4(tint * (0.5 + 0.5 * wave), 1.0) * color;\n}\n";
    let graph = shader_graph(source, None).unwrap();
    let probe = probe(source, &graph, &ProbeOptions::default()).unwrap();
    let index = |label: &str| {
        probe
            .selectors
            .iter()
            .find(|s| &source[graph.nodes[s.node].bytes.clone()] == label)
            .unwrap()
            .index
    };
    // A 16x16 white sprite: the center pixel samples uv = (0.53125, 0.53125).
    let uv = 8.5_f64 / 16.0;
    let time = 0.3_f64;
    let wave = (uv * 20.0 + time).sin();
    let wave_index = index("float wave = sin(uv.y * 20.0 + time);");
    // (selector, channel, signed, expected RGB at the center pixel)
    let cases = [
        (wave_index, 0, 0.0, [wave.clamp(0.0, 1.0); 3]),
        (wave_index, 0, 1.0, [wave * 0.5 + 0.5; 3]),
        (
            index("vec2 shifted = uv + vec2(0.25, -0.125);"),
            0,
            0.0,
            [uv + 0.25, uv - 0.125, 0.0],
        ),
        // Channel 2 paints green as gray. The branch below the declaration
        // has not run yet, so the declared tint is still visible.
        (
            index("vec3 tint = vec3(uv.x, 0.5, 1.0 - uv.y);"),
            2,
            0.0,
            [0.5; 3],
        ),
    ];
    let mut checks = String::new();
    for (k, channel, signed, rgb) in cases {
        checks.push_str(&format!(
            "  {{{k}, {channel}, {signed:.1}, {{{}, {}, {}}}}},\n",
            rgb[0], rgb[1], rgb[2]
        ));
    }
    let program = format!(
        r#"local source = [==[{}]==]
local cases = {{
{checks}}}
function love.load()
    local g = love.graphics
    local shader = g.newShader(source)
    local white = love.image.newImageData(16, 16)
    white:mapPixel(function() return 1, 1, 1, 1 end)
    local sprite = g.newImage(white)
    local canvas = g.newCanvas(16, 16)
    shader:send("time", {time})
    local failed = 0
    for _, case in ipairs(cases) do
        shader:send("tuaProbe", case[1])
        shader:send("tuaProbeChannel", case[2])
        shader:send("tuaProbeSigned", case[3])
        g.setCanvas(canvas)
        g.clear(0, 0, 0, 0)
        g.setShader(shader)
        g.draw(sprite)
        g.setShader()
        g.setCanvas()
        local r, gr, b = canvas:newImageData():getPixel(8, 8)
        local want = case[4]
        for c, got in ipairs({{r, gr, b}}) do
            if math.abs(got - want[c]) > 2 / 255 then
                failed = failed + 1
                print(("probe %d channel %d: got %f want %f"):format(case[1], c, got, want[c]))
            end
        end
    end
    print(failed == 0 and "PROBE readback passed" or "PROBE readback failed")
    love.event.quit(failed == 0 and 0 or 1)
end
"#,
        standalone(&probe)
    );
    let dir = run_dir("love");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.lua"), program).unwrap();
    let mut love = Command::new(env::var_os("TUA_LOVE_BIN").unwrap_or_else(|| "love".into()));
    love.arg(&dir);
    if cfg!(target_os = "macos") {
        love.args(["-ApplePersistenceIgnoreState", "YES"]);
    }
    let output = love.output().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    let report = String::from_utf8_lossy(&output.stdout);
    println!("{report}");
    assert!(
        report.contains("PROBE readback passed"),
        "{report}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn every_requested_node_gets_a_selector_or_a_reason() {
    let source = "float helper(float x)\n{\n    for (int j = 0; j < 3; ++j)\n    {\n        x += 0.25;\n    }\n    return x;\n}\n\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float shade = helper(uv.x);\n    return vec4(shade) * color;\n}\n";
    let graph = shader_graph(source, None).unwrap();
    let ids: Vec<String> = graph.nodes.iter().map(|n| n.id.clone()).collect();
    let probe = probe(
        source,
        &graph,
        &ProbeOptions {
            nodes: Some(ids.clone()),
            ..ProbeOptions::default()
        },
    )
    .unwrap();
    for (i, n) in graph.nodes.iter().enumerate() {
        let answered = probe.selectors.iter().any(|s| s.node == i)
            || probe.refusals.iter().any(|r| r.node == i);
        assert!(
            answered,
            "{} {:?} has no answer",
            n.kind,
            &source[n.bytes.clone()]
        );
    }
    // The helper's loop counter cannot take a statement before it, so it is
    // explained rather than silently dropped.
    let init = graph
        .nodes
        .iter()
        .position(|n| n.kind == "local_declaration" && &source[n.bytes.clone()] == "int j = 0;")
        .unwrap();
    assert_eq!(
        probe
            .refusals
            .iter()
            .find(|r| r.node == init)
            .unwrap()
            .reason,
        NOT_PREVIEWABLE
    );
}

const HELPER: &str = "float shade(float x)\n{\n    float lifted = x * 0.5 + 0.25;\n    return lifted;\n}\n\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float a = shade(uv.x);\n    float b = shade(uv.y);\n    return vec4(a, b, 0.0, 1.0) * color;\n}\n";

fn all_nodes(graph: &crate::shader_graph::ShaderGraph) -> ProbeOptions {
    ProbeOptions {
        nodes: Some(graph.nodes.iter().map(|n| n.id.clone()).collect()),
        ..ProbeOptions::default()
    }
}

#[test]
fn helper_values_are_captured_at_numbered_call_sites() {
    let graph = shader_graph(HELPER, None).unwrap();
    let probe = probe(HELPER, &graph, &all_nodes(&graph)).unwrap();
    let shade = graph
        .nodes
        .iter()
        .position(|n| n.function.as_ref().is_some_and(|f| f.name == "shade"))
        .unwrap();
    let lifted = selector(&graph, &probe, HELPER, "float lifted = x * 0.5 + 0.25;").unwrap();
    assert_eq!(lifted.helper, Some(shade));
    assert!(!lifted.branch && !lifted.in_loop);
    // Effect values still return directly.
    assert_eq!(
        selector(&graph, &probe, HELPER, "float a = shade(uv.x);")
            .unwrap()
            .helper,
        None
    );
    assert_eq!(probe.sites.len(), 2);
    assert!(probe.sites.iter().all(|s| s.helpers == [shade]));
    assert!(probe
        .source
        .contains("float a = (tuaProbe_site = 0, shade(uv.x));"));
    assert!(probe
        .source
        .contains("float b = (tuaProbe_site = 1, shade(uv.y));"));
    let capture = format!(
        "float lifted = x * 0.5 + 0.25;tuaProbe_take({}, tuaProbe_here(), tuaProbe_raw(lifted)); ",
        lifted.index
    );
    assert!(probe.source.contains(&capture), "{}", probe.source);
    assert!(probe.source.starts_with("float shade(float x)\n"));
    assert_eq!(probe.source.lines().count(), HELPER.lines().count());
    // Without an explicit request, helpers are not instrumented.
    let everything = probe_all(&graph);
    assert!(everything.selectors.iter().all(|s| s.helper.is_none()));
}

fn probe_all(graph: &crate::shader_graph::ShaderGraph) -> Probe {
    probe(HELPER, graph, &ProbeOptions::default()).unwrap()
}

#[test]
fn helper_calls_inside_returns_keep_their_markers() {
    let source = "float shade(float x)\n{\n    return x * 0.5;\n}\n\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(shade(shade(uv.x)), 0.0, 0.0, 1.0) * color;\n}\n";
    let graph = shader_graph(source, None).unwrap();
    let probe = probe(source, &graph, &all_nodes(&graph)).unwrap();
    assert!(probe.source.contains(
        "vec4 tuaProbe_result =  vec4((tuaProbe_site = 0, shade((tuaProbe_site = 1, shade(uv.x)))), 0.0, 0.0, 1.0) * color; if (tuaProbe >= 0)"
    ), "{}", probe.source);
}

/// `shade` runs in both stages, `grow` only in position(), and `tone` only
/// through `shade`.
const SHARED: &str = "float tone(float x)\n{\n    float warm = x * 0.5;\n    return warm;\n}\n\nfloat shade(float x)\n{\n    float lifted = tone(x) + 0.25;\n    return lifted;\n}\n\nfloat grow(float x)\n{\n    float more = x + 1.0;\n    return more;\n}\n\n#ifdef VERTEX\nvec4 position(mat4 transform, vec4 pos)\n{\n    pos.x += shade(0.0) - 0.25 + grow(0.0) - 1.0;\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float a = shade(uv.x);\n    float b = shade(uv.y);\n    return vec4(a, b, tone(1.0), 1.0) * color;\n}\n#endif\n";

#[test]
fn shared_helpers_are_captured_in_the_pixel_stage() {
    let graph = shader_graph(SHARED, None).unwrap();
    let probe = probe(SHARED, &graph, &all_nodes(&graph)).unwrap();
    let function = |name: &str| {
        graph
            .nodes
            .iter()
            .position(|n| n.function.as_ref().is_some_and(|f| f.name == name))
            .unwrap()
    };
    let (shade, tone) = (function("shade"), function("tone"));
    let lifted = selector(&graph, &probe, SHARED, "float lifted = tone(x) + 0.25;").unwrap();
    assert_eq!(lifted.helper, Some(shade));
    assert_eq!(lifted.stage, "pixel");
    // Nested helpers belong to a call. position()'s call to the shared helper
    // is not a site; its call to its own helper comes last.
    let sites: Vec<_> = probe.sites.iter().map(|s| s.helpers.clone()).collect();
    assert_eq!(
        sites,
        [
            vec![shade, tone],
            vec![shade, tone],
            vec![tone],
            vec![function("grow")]
        ]
    );
    // Both units declare the prelude before LÖVE's marker, so the helper
    // compiles in each and the user's lines keep their numbers.
    for unit in [&probe.pixel, &probe.vertex] {
        let (header, user) = unit.split_once("#line 1 1\n").unwrap();
        assert!(header.ends_with(&format!("{PRELUDE}\n{STAGE_PRELUDE}")));
        assert_eq!(user, probe.source);
    }
    assert_eq!(probe.source.lines().count(), SHARED.lines().count());
}

#[test]
fn helpers_only_position_runs_are_captured_per_vertex() {
    let graph = shader_graph(SHARED, None).unwrap();
    let probe = probe(SHARED, &graph, &all_nodes(&graph)).unwrap();
    let more = selector(&graph, &probe, SHARED, "float more = x + 1.0;").unwrap();
    assert_eq!(more.stage, "vertex");
    assert_eq!(probe.sites.last().unwrap().helpers, [more.helper.unwrap()]);
    assert!(
        probe.source.contains("true, tuaProbe_raw(more))")
            || probe
                .source
                .contains("tuaProbe_here(), tuaProbe_raw(more))")
    );
}

/// Four levels of helpers, as noise shaders have.
const NESTED: &str = "extern bool soft;
float hash(float n) { return fract(sin(n) * 43.5); }
float noise(float x) { return hash(x) + hash(x + 1.0); }
float sum(float x) { float f = 0.5 * noise(x); f += abs(noise(2.0 * x)); return f; }
float pick(float x) { return soft ? sum(x) : noise(x); }
vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)
{
    return vec4(vec3(sum(uv.x) * pick(uv.y)), 1.0);
}
";

#[test]
fn helper_calls_are_recorded_in_place_instead_of_copied() {
    let graph = shader_graph(NESTED, None).unwrap();
    let probe = probe(NESTED, &graph, &all_nodes(&graph)).unwrap();
    let at = |text: &str| selector(&graph, &probe, NESTED, text).unwrap().index;
    let (whole, abs, call) = (
        at("0.5 * noise(x)"),
        at("abs(noise(2.0 * x))"),
        at("noise(2.0 * x)"),
    );
    assert!(probe.source.contains(&format!(
        "f += tuaProbe_at({abs}, tuaProbe_here(), abs(tuaProbe_at({call}, tuaProbe_here(), noise(2.0 * x))));"
    )), "{}", probe.source);
    assert!(probe.source.contains(&format!(
        "float f = tuaProbe_at({whole}, tuaProbe_here(), 0.5 * tuaProbe_at("
    )));
    // Only one side of `?:` runs, so its calls keep a copy that only their own
    // preview runs.
    let body = probe
        .source
        .lines()
        .find(|l| l.starts_with("float pick"))
        .unwrap();
    assert!(
        body.contains("if (tuaProbe == ") && body.contains("tuaProbe_seen < 0.5) tuaProbe_take(")
    );
    assert_eq!(probe.source.lines().count(), NESTED.lines().count());
    // Outside effect(), no helper runs more often than the author wrote.
    let noise = probe
        .source
        .lines()
        .find(|l| l.starts_with("float sum"))
        .unwrap();
    assert_eq!(noise.matches("noise(").count(), 2);
}

/// As 3D libraries write them: LÖVE compiles these only as a vertex stage.
const UNGUARDED: &str = "extern mat4 view;
extern float size;
attribute vec3 VertexNormal;
varying vec3 normal;
float lift = size * 2.0;
vec4 position(mat4 transform, vec4 vertex)
{
    normal = VertexNormal;
    vec4 moved = vertex + vec4(normal, 0.0) * lift;
    return transform * moved;
}
";

#[test]
fn code_with_only_position_stays_out_of_the_pixel_stage() {
    let graph = shader_graph(UNGUARDED, None).unwrap();
    for options in [all_nodes(&graph), ProbeOptions::default()] {
        let probe = probe(UNGUARDED, &graph, &options).unwrap();
        let desktop = probe.desktop.as_ref().unwrap();
        for pixel in [&probe.pixel, &desktop.pixel] {
            let code = pixel.split("#line 1 1").nth(1).unwrap();
            assert!(code.trim_start().starts_with("vec4 effect("), "{code}");
            assert!(
                !code.contains("VertexNormal") && !code.contains("size"),
                "{code}"
            );
            assert!(!code.contains("tuaProbe_start"), "{code}");
        }
        assert!(probe.vertex.contains("normal = VertexNormal;"));
        assert!(desktop.vertex.contains("lift = size * 2.0;"));
    }
}

#[test]
fn glsl3_loops_have_a_limit_in_both_programs() {
    let source = "#pragma language glsl3\nextern float far;\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 s) {\n  float d = 0.0;\n  while (d < far) d += uv.x;\n  return c * d;\n}\n";
    let (_, probe) = all(source);
    let desktop = probe.desktop.unwrap();
    for pixel in [&probe.pixel, &desktop.pixel] {
        assert!(
            pixel.contains("while ((d < far) && tuaProbe_step()) "),
            "{pixel}"
        );
        assert!(pixel.contains("bool tuaProbe_step() {"));
    }
    // LÖVE itself rejects this loop as GLSL ES 1.00, so nothing is added.
    let (_, old) = all(source.trim_start_matches("#pragma language glsl3\n"));
    assert!(!old.pixel.contains("tuaProbe_step"));
}

#[test]
fn another_canvas_can_take_the_place_of_the_first() {
    let source = "void effect() { love_Canvases[0] = vec4(1.0); love_Canvases[2] = vec4(0.5); }\n";
    let (_, probe) = all(source);
    assert_eq!(probe.canvases, 3);
    let pixel = probe.desktop.unwrap().pixel;
    assert!(pixel.contains("if (tuaProbeCanvas == 2) love_PixelColor = love_Canvases[2];"));
    let (_, one) = all("void effect() { love_PixelColor = vec4(1.0); }\n");
    assert_eq!(one.canvases, 0);
}

/// The instrumented source with its prelude, as stock LÖVE can load it.
fn standalone(probe: &Probe) -> String {
    let stages = if probe.source.contains("tuaProbeStage") {
        STAGE_PRELUDE
    } else {
        ""
    };
    format!("{PRELUDE}\n{stages}{}", probe.source)
}

/// Draw helper captures with stock LÖVE at each call site.
#[test]
#[ignore = "requires stock LÖVE and a graphics session"]
fn helper_probes_paint_each_call_site_in_love() {
    // Pixel (4, 12) of a 16x16 sprite samples uv = (4.5/16, 12.5/16).
    let (u, v) = (4.5_f64 / 16.0, 12.5_f64 / 16.0);
    // (value, site, expected gray)
    assert_captures_in_love(
        HELPER,
        &[
            ("float lifted = x * 0.5 + 0.25;", 0, u * 0.5 + 0.25),
            ("float lifted = x * 0.5 + 0.25;", 1, v * 0.5 + 0.25),
            ("float lifted = x * 0.5 + 0.25;", -1, u * 0.5 + 0.25),
            ("float x", 1, v),
        ],
    );
    // position() also runs shade() and tone(); only pixel calls are shown.
    assert_captures_in_love(
        SHARED,
        &[
            ("float lifted = tone(x) + 0.25;", 0, u * 0.5 + 0.25),
            ("float lifted = tone(x) + 0.25;", 1, v * 0.5 + 0.25),
            ("float warm = x * 0.5;", -1, u * 0.5),
            ("float warm = x * 0.5;", 1, v * 0.5),
            ("float warm = x * 0.5;", 2, 0.5),
            ("float more = x + 1.0;", 3, 1.0),
        ],
    );
    // Vertex values blend between the sprite's corners.
    assert_captures_in_love(
        STAGE_LINK,
        &[("float height = gradient.y;", -1, v * 0.47 + 0.21)],
    );
}

fn assert_captures_in_love(source: &str, cases: &[(&str, i32, f64)]) {
    use std::{env, fs, process::Command};
    let graph = shader_graph(source, None).unwrap();
    let probe = probe(source, &graph, &all_nodes(&graph)).unwrap();
    let checks: String = cases
        .iter()
        .map(|(label, site, gray)| {
            let shown = selector(&graph, &probe, source, label).unwrap();
            let stage = i32::from(shown.stage == "vertex");
            format!("  {{{}, {site}, {gray}, {stage}}},\n", shown.index)
        })
        .collect();
    let program = format!(
        r#"local source = [==[{}]==]
local cases = {{
{checks}}}
function love.load()
    local g = love.graphics
    local shader = g.newShader(source)
    local white = love.image.newImageData(16, 16)
    white:mapPixel(function() return 1, 1, 1, 1 end)
    local sprite = g.newImage(white)
    local canvas = g.newCanvas(16, 16)
    local failed = 0
    for _, case in ipairs(cases) do
        shader:send("tuaProbe", case[1])
        if shader:hasUniform("tuaProbeSite") then shader:send("tuaProbeSite", case[2]) end
        if shader:hasUniform("tuaProbeStage") then shader:send("tuaProbeStage", case[4]) end
        g.setCanvas(canvas)
        g.clear(0, 0, 0, 0)
        g.setShader(shader)
        g.draw(sprite)
        g.setShader()
        g.setCanvas()
        local r = canvas:newImageData():getPixel(4, 12)
        if math.abs(r - case[3]) > 2 / 255 then
            failed = failed + 1
            print(("probe %d site %d: got %f want %f"):format(case[1], case[2], r, case[3]))
        end
    end
    print(failed == 0 and "HELPER readback passed" or "HELPER readback failed")
    love.event.quit(failed == 0 and 0 or 1)
end
"#,
        standalone(&probe)
    );
    let dir = run_dir("helper");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.lua"), program).unwrap();
    let love = env::var_os("TUA_LOVE_BIN").unwrap_or_else(|| "love".into());
    let output = Command::new(love).arg(&dir).output().unwrap();
    let report = String::from_utf8_lossy(&output.stdout);
    fs::remove_dir_all(&dir).ok();
    assert!(
        output.status.success() && report.contains("HELPER readback passed"),
        "{report}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Ids of every node spelled `label`, in source order.
fn ids(graph: &ShaderGraph, source: &str, label: &str) -> Vec<String> {
    graph
        .nodes
        .iter()
        .filter(|n| &source[n.bytes.clone()] == label)
        .map(|n| n.id.clone())
        .collect()
}

fn tune(source: &str, labels: &[&str]) -> Probe {
    let graph = shader_graph(source, None).unwrap();
    let options = ProbeOptions {
        tune: labels
            .iter()
            .flat_map(|label| ids(&graph, source, label))
            .collect(),
        ..ProbeOptions::default()
    };
    probe(source, &graph, &options).unwrap()
}

#[test]
fn a_number_that_fills_a_vector_tunes_each_channel() {
    let source = "vec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    vec3 tint = vec3(0.5);\n    vec3 warm = vec3(1, 0, 2);\n    return vec4(tint * warm, 1.0);\n}\n";
    let names = |probe: &Probe| {
        probe
            .literals
            .iter()
            .map(|l| (l.name.clone(), l.value))
            .collect::<Vec<_>>()
    };
    let split = tune(source, &["0.5", "0.5", "0.5"]);
    assert!(split
        .source
        .contains("vec3 tint = vec3((tuaProbeK0), (tuaProbeK1), (tuaProbeK2));"));
    assert_eq!(names(&split).len(), 3);
    assert!(names(&split).iter().all(|(_, value)| *value == 0.5));
    // Asked once, it stays one number.
    let one = tune(source, &["0.5"]);
    assert!(one.source.contains("vec3 tint = vec3((tuaProbeK0));"));
    let whole = tune(source, &["1", "0", "2"]);
    assert!(whole
        .source
        .contains("vec3((tuaProbeK0), (tuaProbeK1), (tuaProbeK2));"));
}

#[test]
fn tuned_literals_become_uniforms_wherever_their_value_is_shown() {
    let tuned = tune(WAVE, &["0.01"]);
    let [literal] = tuned.literals.as_slice() else {
        panic!("one tuned literal");
    };
    assert_eq!((literal.name.as_str(), literal.value), ("tuaProbeK0", 0.01));
    assert!(tuned.source.contains("uniform mediump float tuaProbeK0; "));
    // The statement and the previewed expression read the same uniform.
    assert!(tuned
        .source
        .contains("uv.x += sin(uv.y * 20.0 + time) * (tuaProbeK0);"));
    assert!(tuned
        .source
        .contains("tuaProbe_raw(sin(uv.y * 20.0 + time) * (tuaProbeK0)));"));
    assert!(!tuned.source.contains("0.01"));
    assert_eq!(tuned.source.lines().count(), WAVE.lines().count());
    // Without a request every literal stays the constant LÖVE compiles.
    let (_, plain) = all(WAVE);
    assert!(plain.literals.is_empty());
    assert!(!plain.source.contains("tuaProbeK"));
}

#[test]
fn tuned_literals_keep_signs_call_sites_and_adjacent_tokens() {
    let source = "float shade(float x)\n{\n    return.25 * x;\n}\n\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float a = uv.x - -0.5;\n    return vec4(shade(0.75), a, shade(shade(0.125)), 1.0) * color;\n}\n";
    let tuned = tune(source, &[".25", "-0.5", "0.75", "0.125"]);
    let values: Vec<_> = tuned.literals.iter().map(|l| l.value).collect();
    assert_eq!(values, [0.25, -0.5, 0.75, 0.125]);
    assert!(
        tuned.source.contains("return(tuaProbeK0) * x;"),
        "{}",
        tuned.source
    );
    assert!(tuned.source.contains("float a = uv.x - (tuaProbeK1);"));
    assert!(
        tuned.source.contains(
            "vec4((tuaProbe_site = 0, shade((tuaProbeK2))), a, (tuaProbe_site = 1, shade((tuaProbe_site = 2, shade((tuaProbeK3))))), 1.0) * color; if"
        ),
        "{}",
        tuned.source
    );
}

#[test]
fn literals_glsl_needs_as_constants_are_not_tuned() {
    let source = "const float SCALE = 0.11;\n#define GAIN 0.12\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    const float fixed_value = 0.13;\n    float sum = 0.0;\n    for (float i = 0.14; i < 4.15; i += 0.16) {\n        sum += 0.17;\n    }\n    if (uv.x > 0.18) sum *= 0.19;\n    int count = 3;\n    return vec4(sum * SCALE * GAIN * fixed_value * float(count)) * color;\n}\n";
    let tuned = tune(
        source,
        &[
            "0.11", "0.12", "0.13", "0.14", "4.15", "0.16", "0.17", "0.18", "0.19", "3",
        ],
    );
    let values: Vec<_> = tuned.literals.iter().map(|l| l.value).collect();
    assert_eq!(values, [0.17, 0.18, 0.19], "{}", tuned.source);
}

const TWO_STAGE: &str = "float shade(float x)\n{\n    return x * 0.5;\n}\n\n#ifdef VERTEX\nvec4 position(mat4 transform, vec4 pos)\n{\n    pos.x += shade(4.0);\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(shade(uv.x) + 0.25) * color;\n}\n#endif\n";

#[test]
fn tuned_literals_reach_both_stages_next_to_their_function() {
    let tuned = tune(TWO_STAGE, &["0.5", "4.0", "0.25"]);
    let values: Vec<_> = tuned.literals.iter().map(|l| l.value).collect();
    assert_eq!(values, [0.5, 4.0, 0.25]);
    // Each uniform is declared inside the same #ifdef as its only reader.
    let source = &tuned.source;
    assert!(
        source.starts_with("uniform mediump float tuaProbeK0; float shade("),
        "{source}"
    );
    assert!(source.contains("#ifdef VERTEX\nuniform mediump float tuaProbeK1; vec4 position("));
    assert!(source.contains("pos.x += shade((tuaProbeK1));"));
    let pixel = &source[source.find("#ifdef PIXEL").unwrap()..];
    assert!(pixel.contains("uniform mediump float tuaProbeK2; "));
    assert_eq!(source.lines().count(), TWO_STAGE.lines().count());
    assert_eq!(source.matches("uniform mediump float tuaProbeK").count(), 3);
}

#[test]
fn a_request_tunes_a_bounded_number_of_literals() {
    let terms: Vec<String> = (1..=12).map(|i| format!("{i}.5")).collect();
    let source = format!(
        "vec4 effect(vec4 c, Image t, vec2 uv, vec2 s) {{ return vec4({}); }}",
        terms.join(" + ")
    );
    let labels: Vec<&str> = terms.iter().map(String::as_str).collect();
    assert_eq!(tune(&source, &labels).literals.len(), MAX_LITERALS);
}

/// Every float literal in the examples can be tuned, or is left alone, and
/// the result still compiles as LÖVE's GLES units.
#[test]
#[ignore = "requires glslangValidator"]
fn tuned_example_probes_compile_as_gles_units() {
    use std::{env, fs, process::Command};
    let validator =
        env::var_os("TUA_GLSLANG_VALIDATOR").unwrap_or_else(|| "glslangValidator".into());
    let dir = run_dir("tuned");
    fs::create_dir_all(&dir).unwrap();
    let mut compiled = 0;
    for (name, source) in fixtures().into_iter().chain([("two-stage", TWO_STAGE)]) {
        let graph = shader_graph(source, None).unwrap();
        let literals: Vec<String> = graph
            .nodes
            .iter()
            .filter(|n| n.numeric)
            .map(|n| n.id.clone())
            .collect();
        for chunk in literals.chunks(MAX_LITERALS) {
            let options = ProbeOptions {
                tune: chunk.to_vec(),
                ..ProbeOptions::default()
            };
            let Ok(probe) = probe(source, &graph, &options) else {
                continue;
            };
            if probe.literals.is_empty() {
                continue;
            }
            // A literal shared by both stages or used only by position() has
            // to compile in the vertex unit too.
            for (file, unit) in [("unit.frag", &probe.pixel), ("unit.vert", &probe.vertex)] {
                let file = dir.join(file);
                fs::write(&file, unit).unwrap();
                let output = Command::new(&validator).arg(&file).output().unwrap();
                assert!(
                    output.status.success(),
                    "{name}: {}",
                    String::from_utf8_lossy(&output.stdout)
                );
                compiled += 1;
            }
        }
    }
    fs::remove_dir_all(&dir).ok();
    assert!(compiled > 0);
    println!("{compiled} tuned units compiled");
}

/// A tuned probe with a new value paints what stock LÖVE paints after the
/// same value is written to GLSL.
#[test]
#[ignore = "requires stock LÖVE and a graphics session"]
fn tuned_values_match_an_edited_literal_in_love() {
    let source = "vec4 effect(vec4 color, Image texture, vec2 uv, vec2 screen)\n{\n    float wave = sin(uv.x * 6.0);\n    return vec4(uv.x, 0.5 + 0.25 * wave, 0.0, 1.0) * color;\n}\n";
    assert_tuned_matches_edit(source, &[("6.0", "3.0"), ("0.25", "0.4")]);
}

/// The same holds for position(), and for a helper both stages call.
#[test]
#[ignore = "requires stock LÖVE and a graphics session"]
fn tuned_two_stage_values_match_an_edited_literal_in_love() {
    let source = "varying float lift;\nfloat shade(float x)\n{\n    return x * 0.5;\n}\n\n#ifdef VERTEX\nvec4 position(mat4 transform, vec4 pos)\n{\n    lift = shade(VertexTexCoord.x) + 0.125;\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(uv.x, lift * shade(uv.x + 0.75), 0.0, 1.0) * color;\n}\n#endif\n";
    assert_tuned_matches_edit(source, &[("0.5", "0.8"), ("0.125", "0.3"), ("0.75", "0.2")]);
}

/// Send each edit to a tuned probe and compare with the edited GLSL.
fn assert_tuned_matches_edit(source: &str, edits: &[(&str, &str)]) {
    use std::{env, fs, process::Command};
    let labels: Vec<&str> = edits.iter().map(|(from, _)| *from).collect();
    let tuned = tune(source, &labels);
    assert_eq!(tuned.literals.len(), edits.len());
    let edited = edits
        .iter()
        .fold(source.to_owned(), |text, (from, to)| text.replace(from, to));
    let sends: String = tuned
        .literals
        .iter()
        .zip(edits)
        .map(|(literal, (_, to))| format!(", {} = {to}", literal.name))
        .collect();
    let program = format!(
        r#"local function render(source, values)
    local g = love.graphics
    local shader = g.newShader(source)
    for name, value in pairs(values) do shader:send(name, value) end
    local white = love.image.newImageData(32, 32)
    white:mapPixel(function() return 1, 1, 1, 1 end)
    local canvas = g.newCanvas(32, 32)
    g.setCanvas(canvas)
    g.clear(0, 0, 0, 0)
    g.setShader(shader)
    g.draw(g.newImage(white))
    g.setShader()
    g.setCanvas()
    return canvas:newImageData()
end
function love.load()
    local a = render([==[{}]==], {{ tuaProbe = -1{sends} }})
    local b = render([==[{edited}]==], {{}})
    local failed = 0
    for x = 0, 31 do
        local _, got = a:getPixel(x, 16)
        local _, want = b:getPixel(x, 16)
        if math.abs(got - want) > 1 / 255 then
            failed = failed + 1
            print(("x %d: got %f want %f"):format(x, got, want))
        end
    end
    print(failed == 0 and "TUNED readback passed" or "TUNED readback failed")
    love.event.quit(failed == 0 and 0 or 1)
end
"#,
        standalone(&tuned)
    );
    let dir = run_dir("tune-love");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.lua"), program).unwrap();
    let mut love = Command::new(env::var_os("TUA_LOVE_BIN").unwrap_or_else(|| "love".into()));
    love.arg(&dir);
    if cfg!(target_os = "macos") {
        love.args(["-ApplePersistenceIgnoreState", "YES"]);
    }
    let output = love.output().unwrap();
    fs::remove_dir_all(&dir).ok();
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(
        report.contains("TUNED readback passed"),
        "{report}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

const DIRECTIVES: &str = "#define PI 3.14159\n#define HALF (0.5)\n#define BUMP(v) (v += 0.5)\n\n#ifdef VERTEX\nextern number amount;\nfloat grow(float x)\n{\n    float more = x * HALF + amount;\n    return more;\n}\n\nvec4 position(mat4 transform, vec4 pos)\n{\n    float bend = grow(VertexTexCoord.y);\n#ifdef WOBBLE\n    pos.x += bend;\n#endif\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float wave = uv.x * HALF;\n    float up = wave;\n    float bumped = BUMP(up);\n    return vec4(wave, PI * 0.1, bumped, 1.0) * color;\n}\n#endif\n";

#[test]
fn other_directives_keep_previews_in_both_stages() {
    let graph = shader_graph(DIRECTIVES, None).unwrap();
    let probe = probe(DIRECTIVES, &graph, &all_nodes(&graph)).unwrap();
    assert!(probe.hidden.is_empty());
    for (label, stage) in [
        ("uv.x * HALF", "pixel"),
        ("PI * 0.1", "pixel"),
        ("x * HALF + amount", "vertex"),
        ("float bend = grow(VertexTexCoord.y);", "vertex"),
        // It exists only in the vertex stage, so it is read there.
        ("extern number amount;", "vertex"),
    ] {
        let shown =
            selector(&graph, &probe, DIRECTIVES, label).unwrap_or_else(|| panic!("{label}"));
        assert_eq!(shown.stage, stage, "{label}");
    }
    let names: Vec<_> = probe.inputs.iter().map(|i| i.name.as_str()).collect();
    assert_eq!(names, ["amount"]);
    // Evaluating this macro twice would change the shader.
    let bump = graph
        .nodes
        .iter()
        .position(|n| &DIRECTIVES[n.bytes.clone()] == "BUMP(up)")
        .unwrap();
    let refusal = probe.refusals.iter().find(|r| r.node == bump).unwrap();
    assert_eq!(refusal.reason, SIDE_EFFECTS);
    assert_eq!(probe.source.lines().count(), DIRECTIVES.lines().count());
}

#[test]
fn conditional_entry_functions_explain_why() {
    let two = STAGE_LINK
        .replace("vec4 position", "#ifdef WOBBLE\nvec4 position")
        .replacen("}\n#endif", "}\n#endif\n#endif", 1);
    let graph = shader_graph(&two, None).unwrap();
    let probed = probe(&two, &graph, &all_nodes(&graph)).unwrap();
    // Pixel values still preview.
    assert!(selector(&graph, &probed, &two, "vec2 band = uv;").is_some());
    let [hidden] = probed.hidden.as_slice() else {
        panic!("one hidden position()");
    };
    assert_eq!(hidden.reason, CONDITIONAL_POSITION);
    assert!(two[graph.nodes[hidden.node].bytes.clone()].starts_with("vec4 position"));
    let effect = STAGE_LINK.replace("#ifdef PIXEL", "#ifdef GLOW");
    let graph = shader_graph(&effect, None).unwrap();
    assert_eq!(
        probe(&effect, &graph, &ProbeOptions::default()).err(),
        Some(CONDITIONAL_EFFECT)
    );
}

#[test]
#[ignore = "requires stock LÖVE and a graphics session"]
fn probes_beside_other_directives_paint_in_love() {
    let (u, v) = (4.5_f64 / 16.0, 12.5_f64 / 16.0);
    assert_captures_in_love(
        DIRECTIVES,
        &[
            ("uv.x * HALF", -1, u * 0.5),
            ("PI * 0.1", -1, 0.314159),
            ("float more = x * HALF + amount;", -1, v * 0.5),
        ],
    );
}

/// Whole numbers, defaults, arrays and loops that GLES rejects.
const DESKTOP: &str = "#define STEPS 4\n#define TAU (2 * 3.14159)\nextern float strength = 0.5;\nextern vec2 shift = vec2(1, 0), spare;\nuniform sampler2D mask;\nextern int count;\n\nattribute vec4 unused;\nvoid bump(inout float x)\n{\n    x += 1;\n}\nfloat[2] pair(float x)\n{\n    return float[2](x, 1);\n}\nfloat weigh(float x, int i)\n{\n    return x / STEPS * i;\n}\n\nvec4 effect(vec4 color, sampler2D texture, highp vec2 uv, vec2 screen)\n{\n    float kernel[3] = float[3](1, 2, 1);\n    float spare[2];\n    spare[0] = pair(uv.x)[0];\n    float sum = 0;\n    if (uv.x > 2) bump(sum); else bump(sum);\n    for (int i = 0; i < count + 3; i++) {\n        sum += kernel[i] * weigh(uv.x * 2, i);\n    }\n    float wave = sin(uv.y * TAU + 1) * 0.5f;\n    vec4 base = Texel(texture, uv + shift * 0) * Texel(mask, uv);\n    return vec4(max(sum, 0), wave > 0 ? 1 : wave, strength, 1) * base;\n}\n";
const WRITES: &str = "#ifdef PIXEL\nextern Image mask;\nvoid effect()\n{\n    vec4 base = Texel(mask, VaryingTexCoord.xy);\n    if (base.a < 0.1) discard;\n    float fade = VaryingTexCoord.x * 0.5;\n    if (fade > 0.4) {\n        love_PixelColor = vec4(1.0);\n        return;\n    }\n    love_PixelColor = base * fade;\n}\n#endif\n#ifdef VERTEX\nvec4 position(mat4 transform, vec4 pos)\n{\n    float lift = pos.y * 2.0;\n    return transform * pos;\n}\n#endif\n";
const CANVASES: &str = "#pragma language glsl3\nvoid effect()\n{\n    float depth = VaryingTexCoord.y;\n    love_Canvases[0] = vec4(depth);\n    love_Canvases[1] = vec4(1.0);\n}\n";
const VERTEX_ONLY: &str = "extern number lift;\nvec4 position(mat4 transform, vec4 pos)\n{\n    float rise = pos.x * lift;\n    return transform * (pos + vec4(0.0, rise, 0.0, 0.0));\n} // end";

#[test]
fn desktop_shaders_get_units_gles_accepts() {
    let graph = shader_graph(DESKTOP, None).unwrap();
    let probe = probe(DESKTOP, &graph, &all_nodes(&graph)).unwrap();
    let desktop = probe.desktop.as_ref().unwrap();
    assert!(desktop
        .pixel
        .starts_with("#version 300 es\n#define LOVE_GLSL1_ON_GLSL3 1"));
    assert!(desktop
        .vertex
        .starts_with("#version 300 es\n#define LOVE_GLSL1_ON_GLSL3 1"));
    let user = desktop.pixel.rsplit_once(MARKER).unwrap().1;
    assert_eq!(user.lines().count(), DESKTOP.lines().count());
    assert!(user.contains("extern float strength ;"));
    assert!(user.contains("return x / float(STEPS) * float(i);"));
    // The authored program is unchanged, so GLES errors still describe it.
    assert!(probe.pixel.contains("extern float strength = 0.5;"));
    let inputs: Vec<_> = probe
        .inputs
        .iter()
        .map(|i| (i.name.as_str(), i.ty, i.default.as_deref()))
        .collect();
    assert_eq!(
        inputs,
        [
            ("strength", "float", Some(&[0.5][..])),
            ("shift", "vec2", Some(&[1.0, 0.0][..])),
            ("spare", "vec2", None),
            ("mask", "Image", None),
            ("count", "int", None),
        ]
    );
    for (label, ty) in [
        ("uv.y * TAU + 1", "float"),
        ("sampler2D texture", "Image"),
        ("uv.x * 2", "float"),
    ] {
        let shown = selector(&graph, &probe, DESKTOP, label).unwrap_or_else(|| panic!("{label}"));
        assert_eq!(shown.ty, ty);
    }
    // The canvas shows these types but does not rewire them.
    let mixed = graph
        .nodes
        .iter()
        .find(|n| &DESKTOP[n.bytes.clone()] == "uv.x * 2")
        .unwrap();
    assert!(!mixed.socket.unwrap().input);
    let planned = crate::shader_graph::edit_graph(DESKTOP, None).unwrap();
    assert!(planned
        .nodes
        .iter()
        .all(|n| n.id != mixed.id || n.socket.is_none()));
}

#[test]
fn effects_that_write_their_color_keep_every_return() {
    for (source, label) in [
        (WRITES, "VaryingTexCoord.x * 0.5"),
        (CANVASES, "float depth = VaryingTexCoord.y;"),
    ] {
        let graph = shader_graph(source, None).unwrap();
        let probe = probe(source, &graph, &all_nodes(&graph)).unwrap();
        assert!(selector(&graph, &probe, source, label).is_some(), "{label}");
        assert!(probe.pixel.contains("\teffect();\n\ttuaProbe_finish();\n"));
        assert_eq!(
            probe.source.matches("return;").count(),
            source.matches("return;").count() + usize::from(source == WRITES)
        );
    }
}

#[test]
fn position_alone_uses_loves_default_pixel_stage() {
    let graph = shader_graph(VERTEX_ONLY, None).unwrap();
    let probe = probe(VERTEX_ONLY, &graph, &all_nodes(&graph)).unwrap();
    let rise = selector(&graph, &probe, VERTEX_ONLY, "float rise = pos.x * lift;").unwrap();
    assert_eq!(rise.stage, "vertex");
    assert!(probe.selectors.iter().all(|s| s.node < graph.nodes.len()));
    assert!(probe.refusals.iter().all(|r| r.node < graph.nodes.len()));
    assert_eq!(probe.inputs.len(), 1);
}

#[test]
fn inputs_only_position_reads_stay_in_the_vertex_stage() {
    let source = "extern vec2 push;\nvec4 position(mat4 transform, vec4 pos)\n{\n    pos.xy += push;\n    return transform * pos;\n}\nvec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)\n{\n    return Texel(image, uv) * color;\n}\n";
    let graph = shader_graph(source, None).unwrap();
    let probe = probe(source, &graph, &all_nodes(&graph)).unwrap();
    let push = selector(&graph, &probe, source, "extern vec2 push;").unwrap();
    assert_eq!(push.stage, "vertex");
}

#[test]
fn initializing_sets_every_unset_variable_in_one_edit() {
    let source = "float f(float p)\n{\n    float a, b = a; // keep\n    vec2 sum;\n    for (int i; i < 3; i++) { sum += p; }\n    float late;\n    late = p;\n    return sum.x + b + late;\n}\n";
    let patch = super::super::initialize_edit(source).unwrap();
    let mut after = source.to_owned();
    after.replace_range(patch.bytes, &patch.new_text);
    assert_eq!(
        after,
        source
            .replace("float a,", "float a = 0.0,")
            .replace("vec2 sum;", "vec2 sum = vec2(0.0);")
            .replace("int i;", "int i = 0;")
    );
    assert!(super::super::initialize_edit(&after).is_err());
}
