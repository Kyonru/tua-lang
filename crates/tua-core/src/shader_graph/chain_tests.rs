use super::{chain::Chain, operations, shader_graph, shader_graph_edit, GraphAction};
use serde_json::{json, Value};

#[path = "color_tests.rs"]
mod colors;
#[path = "math_tests.rs"]
mod math;
#[path = "procedural_tests.rs"]
mod procedural;
#[path = "shape_tests.rs"]
mod shapes;
#[path = "spatial_tests.rs"]
mod spatial;

const PIXEL:&str="vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {\r\n    return Texel(t, /* keep */ uv) * c;\r\n}";
const VERTEX: &str = "vec4 position(mat4 m, vec4 p) {return m * p;}";

fn apply(source: &str, operand: &str, request: Value) -> Result<String, String> {
    let graph = shader_graph(source, None)?;
    let target = graph
        .nodes
        .iter()
        .find(|n| n.socket.is_some_and(|s| s.input) && &source[n.bytes.clone()] == operand)
        .ok_or("Missing input.")?;
    let request_origins = request["trackOrigins"] == true;
    let chain: Chain = serde_json::from_value(request).unwrap();
    let patch = shader_graph_edit(source, &target.id, GraphAction::Chain(&chain), None)?;
    if request_origins {
        assert!(!patch.draft_ranges.is_empty());
        assert!(!patch.new_text.contains('\0'));
    }
    let mut result = source.to_owned();
    result.replace_range(patch.bytes, &patch.new_text);
    Ok(result)
}
fn single(op: &str, output: &str) -> Value {
    json!({"root":{"from":"draft-a","output":output},"nodes":[{"id":"draft-a","operation":op}]})
}

fn insert(source: &str, operand: &str, op: &str) -> Result<String, String> {
    let graph = shader_graph(source, None)?;
    let target = graph
        .nodes
        .iter()
        .find(|n| n.socket.is_some_and(|s| s.input) && &source[n.bytes.clone()] == operand)
        .expect("typed fixture input");
    let patch = shader_graph_edit(source, &target.id, GraphAction::InsertWire(op), None)?;
    let mut result = source.to_owned();
    result.replace_range(patch.bytes, &patch.new_text);
    Ok(result)
}

#[test]
fn wire_insertion_wraps_the_receiving_expression_once() {
    let sample = include_str!("../../../../examples/features/src/assets/subgraphs.glsl");
    assert_eq!(
        insert(sample, "y", "call:signalA").unwrap(),
        sample.replace("cos(y)", "cos(signalA(y))")
    );
    assert!(insert(sample, "v", "call:signalA").is_err());
    let with_helper = format!("vec2 bend(vec2 p) {{ return p * 2.0; }}\n{PIXEL}");
    assert_eq!(
        insert(&with_helper, "uv", "call:bend").unwrap(),
        with_helper.replace("keep */ uv", "keep */ bend(uv)")
    );
    assert!(insert(&with_helper, "c", "call:bend").is_err());
    assert_eq!(
        insert(sample, "y", "sin").unwrap(),
        sample.replace("cos(y)", "cos(sin(y))")
    );
    assert_eq!(
        insert(sample, "x", "cos").unwrap(),
        sample.replace("signalA(x)", "signalA(cos(x))")
    );
    assert_eq!(
        insert(PIXEL, "uv", "normalizeVec2").unwrap(),
        PIXEL.replace("keep */ uv", "keep */ normalize(uv)")
    );
    let src = "float f(float x) { return x + 1.0; }";
    assert_eq!(
        insert(src, "x + 1.0", "multiply").unwrap(),
        src.replace("x + 1.0", "((x + 1.0) * 1.0)")
    );
    assert_eq!(
        insert(src, "x", "smoothstep").unwrap(),
        src.replace("return x", "return smoothstep(0.0, 1.0, x)")
    );
    for op in ["sin", "splitVec2", "swizzleVec2", "vec2Constant", "unknown"] {
        assert!(insert(PIXEL, "uv", op).is_err(), "{op}");
    }
    assert!(insert(PIXEL, "c", "vertexWave2D").is_err());
    assert!(insert("float f(float sin){return sin;}", "sin", "sin").is_err());
}

// Keep the operand distinct from catalog defaults and coordinate probes.
// For instance, Pixel Lines uses 0.25 in one endpoint independently of Width.
fn probe_fixture(ty: &str, stage: &str) -> (String, String) {
    let (source, target) = fixture(ty, stage);
    let operand = target.replace("0.25", "0.314159");
    (source.replace(target, &operand), operand)
}

#[test]
fn catalog_wire_inputs_accept_the_output_type_and_preserve_the_operand() {
    for op in operations().iter().filter(|op| op.wire_input.is_some()) {
        assert!(!op.constant);
        assert_eq!(op.outputs.len(), 1);
        let (source, operand) = probe_fixture(op.outputs[0].ty, op.stage);
        let text = insert(&source, &operand, op.id).unwrap_or_else(|e| panic!("{}: {e}", op.id));
        // Helpers may legitimately use the same literal (e.g. a quarter
        // wavelength). Count only the uses inside the original entry point.
        let entry = source.split_once('{').unwrap().0;
        let body = text.split_once(entry).unwrap().1;
        assert_eq!(body.matches(&operand).count(), 1, "{}: {text}", op.id);
        assert!(!shader_graph(&text, None).unwrap().incomplete);
    }
}

#[test]
fn uv_split_combine_reopens_and_reconnects_one_channel() {
    let chain = json!({"root":{"from":"draft-c","output":"out"},"nodes":[
        {"id":"draft-u","operation":"textureCoords"},
        {"id":"draft-s","operation":"splitVec2","links":{"xy":{"from":"draft-u","output":"out"}}},
        {"id":"draft-c","operation":"combine2","links":{"x":{"from":"draft-s","output":"x"},"y":{"from":"draft-s","output":"y"}}}
    ]});
    let connected = apply(PIXEL, "uv", chain.clone()).unwrap();
    assert_eq!(
        connected,
        PIXEL
            .replace("return", "vec2 tuaWire1 = uv;\r\n    return")
            .replace("keep */ uv", "keep */ vec2(tuaWire1.x, tuaWire1.y)")
    );
    let g = shader_graph(&connected, None).unwrap();
    let initializer = g
        .nodes
        .iter()
        .find(|n| n.socket.is_some_and(|s| s.input) && &connected[n.bytes.clone()] == "uv")
        .unwrap();
    let swap = apply(
        &connected,
        "tuaWire1.x",
        json!({"root":{"from":initializer.id,"output":"y"},"nodes":[]}),
    )
    .unwrap();
    assert_eq!(swap, connected.replace("tuaWire1.x", "tuaWire1.y"));
    let changed = apply(&connected, "tuaWire1.x", single("sin", "out")).unwrap();
    assert_eq!(changed, connected.replace("tuaWire1.x", "sin(0.0)"));
    let wave = include_str!("../../../../examples/features/src/assets/wave.glsl");
    assert!(apply(wave, "uv", chain.clone())
        .unwrap()
        .contains("vec2 tuaWire1 = texture_coords;"));
    let mut cyclic = chain;
    cyclic["nodes"][1]["links"]["xy"]["from"] = json!("draft-c");
    assert!(apply(PIXEL, "uv", cyclic).is_err());
}

#[test]
fn stage_scope_and_side_effects_are_checked_before_emission() {
    assert_eq!(
        apply(VERTEX, "m * p", single("matVecMul", "out")).unwrap(),
        VERTEX.replace("m * p", "(m * p)")
    );
    assert!(apply(VERTEX, "p", single("vertexColor", "out")).is_err());
    assert!(apply(PIXEL, "c", single("vertexPosition", "out")).is_err());
    assert!(apply(PIXEL, "uv", single("sin", "out")).is_err());
    assert!(apply(PIXEL, "uv", single("splitVec2", "rogue")).is_err());
    let source = "void f(){float x=sin(0.1);{float y=0.2;}}";
    let g = shader_graph(source, None).unwrap();
    let from = &g.nodes.iter().find(|n| n.builtin.is_some()).unwrap().id;
    assert!(apply(
        source,
        "0.2",
        json!({"root":{"from":from,"output":"out"},"nodes":[]})
    )
    .is_err());
    assert!(apply("void f(){x=sideEffect()+0.2;}", "0.2", single("cos", "out")).is_err());
    let mut bad = single("sin", "out");
    bad["nodes"][0]["values"] = json!({"angle":"0.5);discard;("});
    assert!(apply("void f(){x=0.2;}", "0.2", bad).is_err());
}

#[test]
fn computed_fanout_and_bridge_evaluate_once() {
    let source = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){return Texel(t, uv) * c;}";
    let g = shader_graph(source, None).unwrap();
    let from = &g.nodes.iter().find(|n| n.builtin.is_some()).unwrap().id;
    let changed = apply(
        source,
        "c",
        json!({"root":{"from":from,"output":"out"},"nodes":[]}),
    )
    .unwrap();
    assert!(changed.ends_with("{vec4 tuaWire1 = Texel(t, uv); return tuaWire1 * tuaWire1;}"));
    assert_eq!(
        apply(&changed, "tuaWire1", single("vertexColor", "out")).unwrap(),
        changed.replace("return tuaWire1", "return c")
    );
    for (bridge, op) in [
        ("sample", "sprite"),
        ("scale", "float"),
        ("mix", "textureColor"),
        ("multiply", "vertexColor"),
        ("over", "textureColor"),
        ("combine", "vec3Constant"),
    ] {
        let mut req = single(op, "out");
        req["bridge"] = json!(bridge);
        let result = apply(source, "c", req).unwrap();
        assert_eq!(
            result.matches("Texel(").count(),
            if matches!(bridge, "over" | "mix" | "sample") {
                2
            } else {
                1
            }
        );
    }
}

fn fixture(ty: &str, stage: &str) -> (String, &'static str) {
    let (body, operand) = match ty {
        "float" => ("vec4(0.25)", "0.25"),
        "vec2" => ("vec4(vec2(0.25), 0.0, 1.0)", "vec2(0.25)"),
        "vec3" => ("vec4(vec3(0.25), 1.0)", "vec3(0.25)"),
        "vec4" => ("vec4(0.25)", "vec4(0.25)"),
        "Image" => ("Texel(t,uv)", "t"),
        "mat3" => ("vec4(mat3(1.0) * vec3(0.25), 1.0)", "mat3(1.0)"),
        "mat4" if stage == "vertex" => ("m * p", "m"),
        "mat4" => ("mat4(1.0) * vec4(1.0, 0.0, 0.0, 0.0)", "mat4(1.0)"),
        _ => unreachable!(),
    };
    if stage == "vertex" {
        let expr = if ty == "mat4" || ty == "vec4" {
            body
        } else {
            unreachable!()
        };
        (
            format!("vec4 position(mat4 m, vec4 p) {{return {expr};}}"),
            operand,
        )
    } else {
        (
            format!("vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {{return {body};}}"),
            operand,
        )
    }
}

#[test]
fn catalog_outputs_reparse_and_reject_wrong_types() {
    let mut ids = std::collections::BTreeSet::new();
    for op in operations() {
        assert!(ids.insert(op.id));
        for output in &op.outputs {
            let request = single(op.id, &output.id);
            let (source, target) = fixture(output.ty, op.stage);
            let text = apply(&source, target, request.clone())
                .unwrap_or_else(|e| panic!("{}: {e}", op.id));
            let mut tracked = request.clone();
            tracked["trackOrigins"] = json!(true);
            assert_eq!(apply(&source, target, tracked).unwrap(), text, "{}", op.id);
            let graph = shader_graph(&text, None).unwrap();
            assert!(!graph.incomplete, "{text}");
            // A bare number is a field on another card, so the connected
            // node would disappear from the graph.
            let (before, after) = source.split_once(target).unwrap();
            let bare = text
                .strip_prefix(before)
                .and_then(|rest| rest.strip_suffix(after))
                .is_some_and(|written| written.parse::<f32>().is_ok());
            assert!(!bare, "{} leaves no card: {text}", op.id);
            let (wrong, operand) = fixture(
                if output.ty == "float" {
                    "vec2"
                } else {
                    "float"
                },
                "pixel",
            );
            assert!(
                apply(&wrong, operand, request.clone()).is_err(),
                "{}",
                op.id
            );
            if op.stage != "any" {
                let (other, operand) = fixture(
                    "vec4",
                    if op.stage == "vertex" {
                        "pixel"
                    } else {
                        "vertex"
                    },
                );
                assert!(apply(&other, operand, request).is_err());
            }
        }
    }
}

// Keep this opt-in: unlike parser tests it starts the stock graphics host.
#[test]
#[ignore = "requires stock LÖVE and a graphics session"]
fn catalog_love_readback() {
    use std::{env, fs, process::Command};
    let dir = env::temp_dir().join(format!("tua-graph-readback-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut fixtures = String::new();
    for op in operations() {
        for output in &op.outputs {
            let (mut source, target) = fixture(output.ty, op.stage);
            if op.category == "Pattern" {
                // Sample the common origin with a constant footprint. Separate
                // raster checks cover subpixel periods and off-axis samples.
                source = source.replace("{return", "{uv = vec2(0.0); return");
            }
            if matches!(op.id, "vertexPosition" | "vertexWave2D") {
                source = source.replace("return vec4(0.25);", "return m * vec4(0.25);");
            }
            let mut shader = apply(&source, target, single(op.id, &output.id)).unwrap();
            if op.love.is_some() && op.stage == "vertex" {
                // Read the actual attribute at the center, without using
                // its value as the clip position.
                shader = format!("varying vec4 probe;\n#ifdef VERTEX\nvec4 position(mat4 m,vec4 p){{probe={}; return m*p;}}\n#endif\n#ifdef PIXEL\nvec4 effect(vec4 c,Image t,vec2 uv,vec2 sc){{return probe;}}\n#endif",
                    shader.split_once("return ").unwrap().1.split(';').next().unwrap());
            }
            // White sprite, white vertex color, center pixel of a 9x9 target.
            // Probe the red component including the catalog's scalar defaults.
            let expected: f64 = match op.id {
                "sprite" | "textureColor" | "screenCoords" | "vertexColor" | "sampleTexture"
                | "vertexPosition" | "matVecMul" | "transformMatrix" | "vertexWave2D" | "cos"
                | "step" | "exp" | "oneMinus" => 1.0,
                "screenSize" | "constantColor" | "meshColor" | "viewFromLocal" => 1.0,
                "vertexTexCoord" | "textureCoords" => 0.5,
                "labColorConvert" | "labComplementary" | "labSplitScheme" | "labDualScheme" => 1.0,
                "maskCombine" if output.id != "subtract" => 1.0,
                "tilingOffset" | "rotateUV" | "twirlUV" | "zoomUV" | "flipUV" => 0.5,
                "textureStrength"
                | "opacity2D"
                | "outline2D"
                | "maskedWaterDisplace"
                | "dissolve2D"
                | "hitFlash"
                | "vignette"
                | "chromaticAberration" => 1.0,
                "waterNoiseUV" => 0.5 * 65.0 / 64.0,
                "waveDistort" => 0.5 + 0.01 * 10.0_f64.sin(),
                "waterDisplace" => 0.5 + (2.0 * 225.0 / 251.0 - 1.0) * 0.02,
                "waterDisplaceV2" => 0.5 - 0.05 * std::f64::consts::FRAC_1_SQRT_2,
                "pixelate" => 4.0 / 9.0,
                "spriteTextureSample" | "fakeDepthShade" | "stackedSpriteSample" => 1.0,
                "billboardUV" if output.id == "mask" => 1.0,
                "billboardUV" => 0.5,
                "parallaxUV" if output.id == "uv" => 0.5,
                "billboardShadow" if output.id == "mask" => 0.42,
                "atlasSliceUV" if output.id == "uv" => 0.125,
                "atlasSliceUV" | "sheetUV" if output.id == "mask" => 1.0,
                "spriteUV" | "sheetUV" => 0.5,
                "curvedUV" if output.id == "mask" => 1.0,
                "curvedUV" | "distortionUV" => 0.5,
                // Too few pixels for scanlines, so they fade out.
                "scanlines" => 1.0,
                "normalLight" => {
                    let (x, y, height) = (-0.2_f64, -0.25_f64, 0.3_f64);
                    let length = (x * x + y * y + height * height).sqrt();
                    let t = (x * x + y * y).sqrt() / 0.9;
                    let fade = 1.0 - t * t * (3.0 - 2.0 * t);
                    let up = height / length + 1.0;
                    let halfway = up
                        / (x * x / (length * length) + y * y / (length * length) + up * up).sqrt();
                    0.3 + fade * height / length + fade * halfway.powi(24) * 0.5
                }
                "complexConjugate" => 0.5,
                "complexReciprocal" | "complexDivide" => 1.0,
                "complexExp" => 1.0_f64.cos(),
                "quaternionToAngleAxis" if output.id == "axis" => 1.0,
                "quaternionRotateVector" => 1.0,
                "reflectionSymmetry" | "rotationSymmetry" => 0.5,
                "tilingSymmetry" if output.id == "cellindex" => 1.0,
                "tilingSymmetry" => 0.5,
                "randomColor" if output.id == "rgb" => 0.75,
                "simpleNoise" => 97.0 / 289.0,
                "gradientNoise" => 257.0 / 289.0,
                "fBMNoise" => (8.0 * 257.0 + 4.0 * 276.0 + 2.0 * 178.0 + 16.0) / (15.0 * 289.0),
                "truchetTiles" if output.id == "tileuv" => 2.0 / 9.0,
                "truchetTiles" if output.id == "mask" => 0.253,
                "ripple" => 0.5 + 0.01 * 10.0_f64.sin(),
                "voronoiCells" => 0.59128,
                "checkerboard" => 0.5,
                _ if op.category == "Pattern" => 1.0,
                "halftoneMono" => 0.5,
                "halftoneColor" => 1.0,
                "pixelPoint" | "pixelPointGrid" | "pixelRay" | "pixelRays" | "pixelLine"
                | "pixelLines" => 1.0,
                "sDFSoftBoolean" if output.id != "union" => 0.025,
                "sDFSample" => 0.5,
                "sDFSampleStrip" => 1.0,
                "maskRange" => 0.5,
                "compositeAlpha" | "invertColor" => 1.0,
                "gammaCorrect" => 0.0001_f64.powf(1.0 / 2.2),
                "normalMatrix" => 0.25,
                "clipFromLocal" | "clipFromView" => 2.0 / 9.0,
                "normalize" => 1.0 / 3.0_f64.sqrt(),
                "normalizeVec2" => 1.0 / 2.0_f64.sqrt(),
                _ => 0.0,
            };
            fixtures.push_str(&format!(
                "  {{'{}.{}', {expected}, [[{shader}]]}},\n",
                op.id, output.id
            ));
        }
    }
    for (i, (preview, committed, red)) in composed_previews().into_iter().enumerate() {
        for (kind, source) in [("preview", preview), ("committed", committed)] {
            fixtures.push_str(&format!("  {{'{kind}-{i}', {red}, [[{source}]]}},\n"));
        }
    }
    for (i, (source, red)) in remap_cases().enumerate() {
        fixtures.push_str(&format!("  {{'remap-{i}', {red}, [[{source}]]}},\n"));
    }
    // A refused wire leaves the original red channel in place. If the
    // planner accepts it by mistake, draw the actual patch to catch sin(0.7).
    for (change, red) in [("float copy=a;", 0.25_f64.sin()), ("(a)=0.7;", 0.2)] {
        let source = RESULT_SHADER.replace("WRITE", change);
        let request = helper_sine(&source, "out");
        let shader = apply(&source, "0.2", request).unwrap_or(source);
        fixtures.push_str(&format!("  {{'helper {change}', {red}, [[{shader}]]}},\n"));
    }
    colors::fixtures(&mut fixtures);
    spatial::fixtures(&mut fixtures);
    math::fixtures(&mut fixtures);
    procedural::fixtures(&mut fixtures);
    shapes::fixtures(&mut fixtures);
    let program = include_str!("readback.lua")
        .replace("-- FIXTURES", &fixtures)
        .replace(
            "-- TILES",
            include_str!("../../../../examples/features/src/assets/color-tiles.glsl"),
        )
        .replace(
            "-- PRINT",
            include_str!("../../../../examples/features/src/assets/screen-print.glsl"),
        )
        .replace("-- DISTANCE MASKS", include_str!("sdf.glsl"))
        .replace(
            "-- ECLIPSE",
            include_str!("../../../../examples/features/src/assets/eclipse.glsl"),
        )
        .replace("-- PIXEL MASKS", include_str!("pixel.glsl"))
        .replace("-- DEPTH", include_str!("depth.glsl"))
        .replace("-- EFFECTS", include_str!("effect.glsl"))
        .replace(
            "-- LAYERS",
            include_str!("../../../../examples/features/src/assets/color-layers.glsl"),
        );
    fs::write(dir.join("main.lua"), program).unwrap();
    let mut love = Command::new(env::var_os("TUA_LOVE_BIN").unwrap_or_else(|| "love".into()));
    love.arg(&dir);
    // Avoid a window restoration prompt in the temporary graphics host.
    if cfg!(target_os = "macos") {
        love.args(["-ApplePersistenceIgnoreState", "YES"]);
    }
    let result = love.output();
    fs::remove_dir_all(dir).unwrap();
    let output = result.unwrap();
    let report = String::from_utf8_lossy(&output.stdout);
    println!("{report}");
    assert!(
        output.status.success() && report.contains("M2 readback passed"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn split_channel_into_a_checked_helper_input_preserves_the_call() {
    let source = include_str!("../../../../examples/features/src/assets/subgraphs.glsl");
    for channel in ["x", "y"] {
        let expected = source.replace(
            "float a = signalA(x);",
            &format!("vec2 tuaWire1 = vec2(0.0);\n    float a = signalA(tuaWire1.{channel});"),
        );
        assert_eq!(
            apply(source, "x", single("splitVec2", channel)).unwrap(),
            expected
        );
    }
    let conflict = source.replace("float x = uv.x;", "float sin = 0.0; float x = uv.x;");
    assert!(apply(&conflict, "y", single("sin", "out")).is_err());
    let impure = source.replace("return sin(v", "v++; return sin(v");
    assert!(apply(&impure, "x", single("splitVec2", "x")).is_err());
    let sibling = source.replace("signalA(x);", "signalA(x) + signalA(y);");
    assert!(apply(&sibling, "x", single("splitVec2", "x")).is_err());
}

#[test]
fn stage_parameter_sockets_use_the_declared_names_and_preserve_scope() {
    let source = "extern number time;
vec4 effect(vec4 tint, Image atlas, vec2 uv, vec2 pixel) {return vec4(0.5);}
vec4 position(mat4 transform, vec4 pos) {return transform * pos;}";
    let graph = shader_graph(source, None).unwrap();
    let wire = |declaration: &str, output: &str| {
        let n = graph
            .nodes
            .iter()
            .find(|n| n.kind == "parameter_declaration" && &source[n.bytes.clone()] == declaration)
            .unwrap();
        assert!(n.socket.is_some(), "{declaration}");
        json!({"root":{"from":n.id,"output":output},"nodes":[]})
    };
    for (decl, port, expression) in [
        ("vec4 tint", "r", "tint.r"),
        ("vec2 uv", "x", "uv.x"),
        ("vec2 pixel", "y", "pixel.y"),
    ] {
        assert_eq!(
            apply(source, "0.5", wire(decl, port)).unwrap(),
            source.replace("0.5", expression)
        );
    }
    assert_eq!(
        apply(source, "vec4(0.5)", wire("vec4 tint", "out")).unwrap(),
        source.replace("vec4(0.5)", "tint")
    );
    assert!(apply(source, "vec4(0.5)", wire("vec4 pos", "out")).is_err());
    assert!(apply(source, "vec4(0.5)", wire("mat4 transform", "out")).is_err());
    let sample = json!({"root":{"from":"draft-1","output":"out"}, "nodes":[{
        "id":"draft-1","operation":"sampleTexture","links":{
            "texture":wire("Image atlas", "out")["root"], "uv":wire("vec2 pixel", "out")["root"]
        }
    }]});
    assert_eq!(
        apply(source, "vec4(0.5)", sample).unwrap(),
        source.replace("vec4(0.5)", "Texel(atlas, pixel)")
    );
}

#[test]
fn coordinate_channels_and_local_reads_keep_their_authored_endpoints() {
    let source = include_str!("../../../../examples/features/src/assets/subgraphs.glsl");
    let graph = shader_graph(source, None).unwrap();
    let nodes = &graph.nodes;
    let flow = |token: &str| {
        let (index, channel) = nodes
            .iter()
            .find_map(|node| (&source[node.bytes.clone()] == token).then_some(node.socket?.flow)?)
            .unwrap();
        (&source[nodes[index].bytes.clone()], channel)
    };
    assert_eq!(flow("uv.x"), ("vec2 uv", "x"));
    assert_eq!(flow("uv.y"), ("vec2 uv", "y"));
    assert_eq!(flow("x"), ("uv.x", "out"));
    assert_eq!(flow("y"), ("uv.y", "out"));
    assert_eq!(flow("b"), ("cos(y)", "out"));
    let uv = nodes
        .iter()
        .find(|n| &source[n.bytes.clone()] == "vec2 uv")
        .unwrap();
    let wire = |channel| json!({"root":{"from":uv.id,"output":channel},"nodes":[]});
    assert_eq!(
        apply(source, "x", wire("y")).unwrap(),
        source.replace("signalA(x)", "signalA(uv.y)")
    );
    assert_eq!(
        apply(source, "y", wire("x")).unwrap(),
        source.replace("cos(y)", "cos(uv.x)")
    );
    assert!(apply(source, "x", wire("z")).is_err());
    assert!(apply(source, "x", wire("out")).is_err());
}

#[test]
fn ambiguous_or_written_coordinates_do_not_bypass_their_storage() {
    let base = include_str!("../../../../examples/features/src/assets/subgraphs.glsl");
    for change in [
        "uv.x += 0.5;",
        "uv = screen;",
        "uv.x++;",
        "adjust(uv);",
        "{vec2 uv = screen;}",
    ] {
        let source = base.replace("float a =", &format!("{change} float a ="));
        let g = shader_graph(&source, None).unwrap();
        assert!(
            !g.nodes
                .iter()
                .any(|n| &source[n.bytes.clone()] == "vec2 uv" && n.socket.is_some()),
            "{change}"
        );
    }
    for change in ["x = 1.0;", "x++;", "adjust(x);", "{float x = 0.0;}"] {
        let source = base.replace("float a =", &format!("{change} float a ="));
        let g = shader_graph(&source, None).unwrap();
        assert!(
            !g.nodes
                .iter()
                .any(|n| &source[n.bytes.clone()] == "x"
                    && n.socket.is_some_and(|s| s.flow.is_some())),
            "{change}"
        );
    }
}

#[test]
fn love_inputs_keep_their_type_and_channel_without_user_uniforms() {
    let body = "vec4 effect(vec4 c,Image t,vec2 uv,vec2 sc){return vec4(0.25);}";
    let size = |output| single("screenSize", output);
    let x = apply(body, "0.25", size("width")).unwrap();
    assert_eq!(x, body.replace("0.25", "love_ScreenSize.x"));
    let graph = shader_graph(&x, None).unwrap();
    let port = graph
        .nodes
        .iter()
        .find(|n| n.kind == "field_expression" && &x[n.bytes.clone()] == "love_ScreenSize.x")
        .unwrap();
    assert_eq!(port.socket.unwrap().love, Some(("screenSize", "width")));
    assert_eq!(port.socket.unwrap().ty, "float");
    let other = apply(
        &x,
        "love_ScreenSize.x",
        json!({"root":{"from":port.id,"output":"height"},"nodes":[]}),
    )
    .unwrap();
    assert_eq!(other, body.replace("0.25", "love_ScreenSize.y"));
    assert_eq!(
        apply(PIXEL, "uv", size("size")).unwrap(),
        PIXEL.replace("keep */ uv", "keep */ love_ScreenSize.xy")
    );
    assert!(apply(body, "0.25", size("size")).is_err());
    assert!(apply(body, "0.25", size("bogus")).is_err());
    assert!(apply(
        &body.replace("vec2 sc", "vec2 love_ScreenSize"),
        "0.25",
        size("width")
    )
    .is_err());
    let shadow = VERTEX
        .replace("mat4 m", "mat4 TransformMatrix")
        .replace("m * p", "TransformMatrix * p");
    assert!(apply(&shadow, "TransformMatrix", single("viewFromLocal", "out")).is_err());
    let alias = VERTEX.replace("m * p", "ProjectionMatrix * p");
    let graph = shader_graph(&alias, None).unwrap();
    assert!(graph.nodes.iter().any(|n| n
        .socket
        .is_some_and(|s| s.love == Some(("clipFromView", "out")))));
}

#[test]
fn preview_stops_at_the_selected_output_and_leaves_drafts_uncommitted() {
    let src = "vec4 effect(vec4 c, Image t, vec2 coords, vec2 sc) {
    float x = /*keep*/ coords.x;
    float y = coords.y;
    float a = sin(x);
    return vec4(a, y, 0.0, 1.0);
}";
    let graph = shader_graph(src, None).unwrap();
    let preview = |v| super::preview_chain(src, &graph, &serde_json::from_value(v).unwrap());
    let id = |expr: &str| {
        &graph
            .nodes
            .iter()
            .find(|n| &src[n.bytes.clone()] == expr && n.socket.is_some())
            .unwrap()
            .id
    };
    assert_eq!(
        preview(json!({"root":{"from":id("sin(x)"),"output":"out"},"nodes":[]})).unwrap(),
        "float x = /*keep*/ coords.x;\nsin(x)"
    );
    assert_eq!(
        preview(single("screenSize", "height")).unwrap(),
        "love_ScreenSize.y"
    );
    assert_eq!(preview(single("textureCoords", "out")).unwrap(), "coords");
    assert_eq!(preview(json!({"root":{"from":"draft-op","output":"out"},"nodes":[
        {"id":"draft-op","operation":"cos","links":{"angle":{"from":id("vec2 coords"),"output":"y"}}}
    ]})).unwrap(), "cos(coords.y)");
    assert!(preview(single("screenSize", "z")).is_err());
    assert!(
        preview(json!({"root":{"from":"draft-op","output":"out"},"nodes":[
            {"id":"draft-op","operation":"cos","links":{"angle":{"from":"draft-op","output":"out"}}}
        ]}))
        .is_err()
    );
    let empty = shader_graph("", None).unwrap();
    let draft = serde_json::from_value(single("sin", "out")).unwrap();
    assert_eq!(
        super::preview_chain("", &empty, &draft).unwrap(),
        "sin(0.0)"
    );
}

fn move_wire(source: &str, op: &str, input: &str) -> Result<String, String> {
    let graph = shader_graph(source, None)?;
    let find = |text: &str| {
        graph
            .nodes
            .iter()
            .find(|n| n.socket.is_some_and(|s| s.input) && &source[n.bytes.clone()] == text)
            .expect("typed operand")
    };
    let patch = shader_graph_edit(
        source,
        &find(input).id,
        GraphAction::MoveWire(&find(op).id),
        None,
    )?;
    let mut result = source.to_owned();
    result.replace_range(patch.bytes, &patch.new_text);
    Ok(result)
}

#[test]
fn moving_a_canvas_operation_keeps_both_operands_and_untouched_source() {
    let shader = include_str!("../../../../examples/features/src/assets/subgraphs.glsl")
        .replace("cos(y)", "cos(sin(uv.x))")
        .replace("float b", "// π\n    float b")
        .replace('\n', "\r\n");
    let sample = include_str!("../../../../examples/features/src/assets/subgraphs.glsl");
    assert_eq!(
        move_wire(sample, "signalA(x)", "y").unwrap(),
        sample
            .replace("signalA(x)", "x")
            .replace("cos(y)", "cos(signalA(y))")
    );
    let shadow = "float f(float x) { float a = cos(x); float cos = 1.0; return a + cos; }";
    assert!(move_wire(shadow, "cos(x)", "cos").is_err());
    let moved = shader
        .replace("signalA(x)", "signalA(sin(x))")
        .replace("cos(sin(uv.x))", "cos(uv.x)");
    assert_eq!(move_wire(&shader, "sin(uv.x)", "x").unwrap(), moved);
    assert_eq!(
        move_wire(&moved, "sin(x)", "uv.x").unwrap(),
        shader
            .replace("float x = uv.x", "float x = sin(uv.x)")
            .replace("cos(sin(uv.x))", "cos(uv.x)")
    );
    for input in ["v", "sin(uv.x)"] {
        assert!(move_wire(&shader, "sin(uv.x)", input).is_err(), "{input}");
    }
    let src = "float f(float x, float y) { return cos(sin(x)) + y; }";
    assert!(move_wire(src, "sin(x)", "x").is_err());
    for (op, target) in [("cos(sin(x))", "x"), ("sin(x)", "cos(sin(x))")] {
        assert_eq!(
            move_wire(src, op, target).unwrap(),
            src.replace("cos(sin(x))", "sin(cos(x))")
        );
    }
    let src = "float f(float x, float y) { return clamp(x + y, 0.1, 0.70) * y; }";
    assert!(move_wire(src, "x + y", "0.1").is_err());
    let src = "float f(float x, float y) { return y * clamp(x + y, 0.1, 0.70); }";
    assert_eq!(
        move_wire(src, "clamp(x + y, 0.1, 0.70)", "y").unwrap(),
        "float f(float x, float y) { return clamp(y, 0.1, 0.70) * (x + y); }"
    );
    let vector = "vec2 f(vec2 u, float x) { return normalize(u) * x; }";
    assert!(move_wire(vector, "normalize(u)", "x").is_err());
}

#[test]
fn canvas_chain_insertion_keeps_settings_and_rejects_an_occupied_input() {
    let src = "float f(float x) { return sin(x); }";
    let mut chain = single("multiply", "out");
    chain["insert"] = json!(true);
    chain["nodes"][0]["values"] = json!({"b":"2.75"});
    assert_eq!(
        apply(src, "x", chain.clone()).unwrap(),
        src.replace("sin(x)", "sin((x * 2.75))")
    );
    chain["nodes"][0]["links"] = json!({"a":{"from":"draft-b","output":"out"}});
    chain["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"draft-b","operation":"cos"}));
    assert!(apply(src, "x", chain).is_err());
}

fn authored_chain(source: &str, expr: &str, operation: &str, input: &str) -> Value {
    let graph = shader_graph(source, None).unwrap();
    let node = graph
        .nodes
        .iter()
        .find(|n| &source[n.bytes.clone()] == expr && n.socket.is_some_and(|s| s.input))
        .unwrap();
    json!({"root":{"from":"draft-op","output":"out"},"nodes":[{
        "id":"draft-op","operation":operation,"links":{(input):{"from":node.id,"output":"out"}}
    }]})
}

#[test]
fn wire_from_a_read_cannot_cross_a_write_to_its_binding() {
    let shader = "void change(out float v){v=0.7;}
        vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){
            float u=uv.x; float a=cos(u); WRITE return vec4(a,0.2,0.0,1.0);
        }";
    for change in ["u=0.7;", "u++;", "(u) += 0.3;", "change(u);"] {
        let source = shader.replace("WRITE", change);
        let request = authored_chain(&source, "u", "sin", "angle");
        assert!(apply(&source, "0.2", request).is_err(), "{change}");
    }
    let unchanged = shader.replace("WRITE", "float b=sin(u);");
    let request = authored_chain(&unchanged, "u", "sin", "angle");
    assert_eq!(
        apply(&unchanged, "0.2", request).unwrap(),
        unchanged.replace("0.2", "sin(u)")
    );

    let vector = "float f(vec4 p){ vec4 v=p; float a=length(v); v.x=0.5; return a+0.2; }";
    let request = authored_chain(vector, "v", "length", "vec");
    assert!(apply(vector, "0.2", request).is_err());
}

fn helper_sine(source: &str, output: &str) -> Value {
    let graph = shader_graph(source, None).unwrap();
    let call = graph.nodes.iter().find(|n| !n.results.is_empty()).unwrap();
    let mut request = single("sin", "out");
    request["nodes"][0]["links"] = json!({"angle":{"from":call.id,"output":output}});
    request
}

const RESULT_SHADER: &str = "float signal(float x){return x * 0.5;}
    vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){
        float a = signal(uv.x);
        float before = a;
        WRITE
        return vec4(0.2, a, before, 1.0);
    }";

#[test]
fn helper_results_stop_at_possible_writes_but_keep_earlier_reads() {
    for change in [
        "a=0.7;",
        "(a)=0.7;",
        "((a)) += 0.3;",
        "(a)++;",
        "change(a);",
        "if (uv.y > 0.0) { a=0.7; }",
    ] {
        let source = format!(
            "void change(out float v){{v=0.7;}}\n{}",
            RESULT_SHADER.replace("WRITE", change)
        );
        let graph = shader_graph(&source, None).unwrap();
        let reads: Vec<_> = graph
            .nodes
            .iter()
            .filter(|n| n.kind == "identifier" && &source[n.bytes.clone()] == "a")
            .collect();
        assert!(reads[1].result_source.is_some(), "{change}");
        for n in &reads[2..] {
            assert!(n.result_source.is_none(), "{change}");
            assert!(n.socket.is_none_or(|s| s.flow.is_none()), "{change}");
        }
        let chain = helper_sine(&source, "out");
        assert!(apply(&source, "0.2", chain.clone()).is_err(), "{change}");
        assert!(apply(&source, "a", chain).is_ok(), "{change}");
    }
}

#[test]
fn helper_output_writes_are_per_port_and_component_reads_are_safe() {
    let pair = "float pair(float x, out float y){y=x*0.5; return x;}
        vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){
            float b; float a=pair(uv.x,b); (b)=0.7; return vec4(0.2,a,b,1.0);
        }";
    assert!(apply(pair, "0.2", helper_sine(pair, "result1")).is_err());
    assert!(apply(pair, "0.2", helper_sine(pair, "out")).is_ok());
    let vector = "vec2 warp(vec2 v){return v*0.5;}
        vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){
            vec2 p=warp(uv); USE return Texel(t,sc);
        }";
    for (action, safe) in [
        ("float r=p.x;", true),
        ("float r=(p).x;", true),
        ("(p).x=0.7;", false),
        ("(p.x)++;", false),
    ] {
        let source = vector.replace("USE", action);
        let request = helper_sine(&source, "out");
        let link = json!({"root":request["nodes"][0]["links"]["angle"],"nodes":[]});
        assert_eq!(apply(&source, "sc", link).is_ok(), safe, "{action}");
    }
}

fn composed_previews() -> [(String, String, f64); 2] {
    [
        ("float", "uv.x + uv.y", "multiply", "a", "((uv.x + uv.y) * 0.5)", "(a * 0.5)", 0.5),
        ("vec4", "c * vec4(0.25)", "length", "vec", "length((c * vec4(0.25)).rgb)", "length(a.rgb)", 3.0_f64.sqrt() / 4.0),
    ].map(|(ty, expr, op, input, expected, committed, red)| {
        let source = format!("vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {{ {ty} a = {expr}; return vec4(0.2); }}");
        let mut request = authored_chain(&source, expr, op, input);
        if op == "multiply" {
            request["nodes"][0]["values"] = json!({"b":"0.5"});
        }
        let graph = shader_graph(&source, None).unwrap();
        let preview = super::preview_chain(&source, &graph, &serde_json::from_value(request.clone()).unwrap()).unwrap();
        let patch = apply(&source, "0.2", request).unwrap();
        assert_eq!(preview, expected);
        assert_eq!(patch, source.replace("vec4(0.2)", &format!("vec4({committed})")));
        (source.replace("vec4(0.2)", &format!("vec4({preview})")), patch, red)
    })
}

#[test]
fn preview_groups_authored_operands_before_arithmetic_and_swizzles() {
    composed_previews();
}

fn remap_cases() -> impl Iterator<Item = (String, f64)> {
    [
        ("0.75", "0.0", "1.0", 0.75),
        ("0.75", "1.0", "0.0", 0.25),
        ("0.75", "0.5", "0.5", 0.0),
        ("0.000025", "0.00005", "0.0", 0.5),
    ]
    .into_iter()
    .map(|(value, min, max, expected)| {
        let mut chain = single("remap", "out");
        chain["nodes"][0]["values"] = json!({
            "value":value, "inmin":min, "inmax":max, "outmin":"0.0", "outmax":"1.0"
        });
        let src = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){return vec4(0.2);}";
        (apply(src, "0.2", chain).unwrap(), expected)
    })
}

#[test]
fn remap_preserves_the_signed_span_and_guards_only_equal_bounds() {
    let reversed = remap_cases().nth(1).unwrap().0;
    assert!(
        reversed.contains("0.0 == 1.0 ? 0.0 : (0.75 - 1.0) / (0.0 - 1.0)"),
        "{reversed}"
    );
}

#[path = "template_tests.rs"]
mod templates;

#[test]
fn draft_components_share_the_vector_before_selecting_lanes() {
    let src = "vec4 effect(vec4 tint, Image image, vec2 uv, vec2 sc) { return vec4(1.0); }";
    let chain = json!({"root":{"from":"draft-result","output":"out"},"nodes":[
        {"id":"draft-sample","operation":"sample:wave"},
        {"id":"draft-result","operation":"rgba","links":{
            "rgb":{"from":"draft-sample","output":"rgb"},
            "alpha":{"from":"draft-sample","output":"a"}
        }}
    ]});
    let changed = apply(src, "vec4(1.0)", chain).unwrap();
    assert!(changed.contains("vec4 tuaWire1 = tuaPresetWave("));
    assert!(changed.contains("return vec4(tuaWire1.rgb, tuaWire1.a);"));
    let graph = shader_graph(&changed, None).unwrap();
    for part in ["rgb", "a"] {
        let read = graph
            .nodes
            .iter()
            .find(|n| changed[n.bytes.clone()] == format!("tuaWire1.{part}"))
            .unwrap();
        let (producer, lane) = read.socket.unwrap().flow.unwrap();
        assert_eq!(lane, part);
        assert!(graph.nodes[producer].socket.unwrap().local.is_some());
    }
    assert!(apply(src, "1.0", single("subtractVec2", "z")).is_err());
    assert!(apply(src, "1.0", single("subtractVec2", "x")).is_ok());
}

#[test]
fn named_draft_and_scoped_rename_preserve_all_component_reads_and_comments() {
    let src = "vec4 effect(vec4 tint, Image image, vec2 uv, vec2 sc) { return Texel(image, uv); }";
    let mut req = json!({"root":{"from":"draft-combine","output":"out"},"nodes":[
        {"id":"draft-pos","operation":"subtractVec2","resultName":"p","values":{"b":"0.5 0.39"},
            "links":{"a":{"from":"draft-uv","output":"out"}}},
        {"id":"draft-uv","operation":"textureCoords"},
        {"id":"draft-combine","operation":"combine2","links":{
            "x":{"from":"draft-pos","output":"x"},"y":{"from":"draft-pos","output":"y"}
        }}
    ]});
    let changed = apply(src, "uv", req.clone()).unwrap();
    assert!(changed.contains("vec2 p = (uv - vec2(0.5, 0.39));"));
    assert!(changed.contains("Texel(image, vec2(p.x, p.y))"));
    let rename = |src: &str, name: &str| -> Result<_, String> {
        let graph = shader_graph(src, None)?;
        let init = graph
            .nodes
            .iter()
            .find(|n| n.socket.is_some_and(|s| s.local.is_some()))
            .unwrap();
        let patch = shader_graph_edit(src, &init.id, GraphAction::RenameResult(name), None)?;
        let mut result = src.to_owned();
        result.replace_range(patch.bytes, &patch.new_text);
        Ok(result)
    };
    let annotated = changed.replace("return", "/* p.y */ return");
    assert_eq!(
        rename(&annotated, "shifted").unwrap(),
        annotated
            .replace(" p =", " shifted =")
            .replace("(p.x", "(shifted.x")
            .replace(", p.y", ", shifted.y")
    );
    assert!(rename(&changed.replace("return", "p.x = 0.0; return"), "shifted").is_err());
    for name in ["uv", "gl_Color", "vec2", "sin", "time", "p.x", "a;discard"] {
        req["nodes"][0]["resultName"] = json!(name);
        assert!(apply(src, "uv", req.clone()).is_err(), "{name}");
        assert!(rename(&changed, name).is_err(), "{name}");
    }
}

#[test]
fn blank_fragment_starter_never_overwrites_a_shader() {
    let start = |src| shader_graph_edit(src, "", GraphAction::StartFragment, None);
    let fragment = start("\r\n").unwrap().new_text;
    assert!(!fragment.replace("\r\n", "").contains('\n'));
    assert!(fragment.contains("return Texel(image, uv) * tint;"));
    assert!(start(&fragment).is_err());
    assert!(start("// keep").is_err());
    let changed = apply(
        &fragment,
        "Texel(image, uv) * tint",
        single("sample:wave", "out"),
    )
    .unwrap();
    assert!(changed.contains("return tuaPresetWave(image, uv, time,"));
}

#[test]
fn direct_component_fanout_reuses_the_stage_parameter_without_a_copy() {
    let linked = json!({"root":{"from":"draft-pos","output":"out"},"nodes":[
        {"id":"draft-pos","operation":"combine2","links":{
            "x":{"from":"draft-uv","output":"x"},"y":{"from":"draft-uv","output":"y"}
        }},
        {"id":"draft-uv","operation":"textureCoords"}
    ]});
    assert_eq!(
        apply(PIXEL, "uv", linked).unwrap(),
        PIXEL.replace("keep */ uv", "keep */ vec2(uv.x, uv.y)")
    );
}

#[test]
fn draft_ranges_distinguish_identical_inputs_and_follow_hoisted_results() {
    let source =
        "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {\r\n    return vec4(/* 🐟 */ 0.25);\r\n}";
    let graph = shader_graph(source, None).unwrap();
    let target = graph.nodes.iter().find(|n| n.numeric).unwrap();
    let request = json!({"trackOrigins":true,"root":{"from":"draft-add","output":"out"},"nodes":[
        {"id":"draft-add","operation":"add","resultName":"sum","links":{
            "a":{"from":"draft-a","output":"out"},"b":{"from":"draft-b","output":"out"}}},
        {"id":"draft-b","operation":"sin"},
        {"id":"draft-a","operation":"sin"}
    ]});
    let chain = serde_json::from_value(request).unwrap();
    let patch = shader_graph_edit(source, &target.id, GraphAction::Chain(&chain), None).unwrap();
    let mut ranges = patch.draft_ranges;
    ranges.sort_by_key(|(i, _)| *i);
    assert_eq!(ranges.len(), 3);
    assert_eq!(
        &patch.new_text[ranges[0].1.clone()],
        "(sin(0.0) + sin(0.0))"
    );
    assert_eq!(&patch.new_text[ranges[1].1.clone()], "sin(0.0)");
    assert_eq!(&patch.new_text[ranges[2].1.clone()], "sin(0.0)");
    assert!(ranges[2].1.end < ranges[1].1.start);
    assert!(patch
        .new_text
        .ends_with(";\r\n    return vec4(/* 🐟 */ sum"));
}

#[test]
fn conversions_are_pure_typed_operations() {
    let source = "extern number gain;\nvec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {\n    int steps = 4;\n    mat2 turn = mat2(0.1, 0.2, 0.3, 0.4);\n    return vec4(uv, 0.375, float(steps));\n}\n";
    // A wire beside a conversion, around it, and into it.
    assert!(insert(source, "0.375", "sin")
        .unwrap()
        .contains("vec4(uv, sin(0.375), float(steps))"));
    assert!(insert(source, "float(steps)", "sin")
        .unwrap()
        .contains("sin(float(steps))"));
    let graph = shader_graph(source, None).unwrap();
    let named = |text: &str| {
        let found = graph.nodes.iter().filter(|n| n.socket.is_some());
        found
            .rev()
            .find(|n| &source[n.bytes.clone()] == text)
            .unwrap()
    };
    assert_eq!(named("float(steps)").socket.unwrap().ty, "float");
    assert_eq!(named("steps").socket.unwrap().ty, "int");
    let gain = graph.nodes.iter().find(|n| n.uniform.is_some()).unwrap();
    let chain = json!({"root": {"from": gain.id, "output": "out"}, "nodes": []});
    assert!(apply(source, "float(steps)", chain.clone())
        .unwrap()
        .contains("0.375, gain)"));
    // An int input takes no float.
    assert!(apply(source, "steps", chain).is_err());
    // A function with a similar name can still have side effects.
    let custom = source.replace("float(steps)", "floaty(steps)").replacen(
        "vec4 effect",
        "float floaty(inout int a) { a += 1; return 1.0; }\nvec4 effect",
        1,
    );
    assert!(insert(&custom, "0.375", "sin").is_err());
    let matrix = source.replace("uv, 0.375", "mat2(1.0, 0.0, 0.0, 1.0) * uv, 0.375");
    assert!(insert(&matrix, "0.375", "sin").is_ok());
}

#[test]
fn a_placed_constant_stays_a_variable() {
    let float = || {
        json!({"root":{"from":"draft-f","output":"out"},"nodes":[
        {"id":"draft-f","operation":"float","values":{"value":"0.4"}}]})
    };
    let shader = |body: &str| {
        format!("vec4 effect(vec4 c, Image tex, vec2 uv, vec2 screen)\n{{\n    {body}\n}}\n")
    };
    let check = |body: &str, operand: &str, request: Value, expected: &str| {
        assert_eq!(
            apply(&shader(body), operand, request).unwrap(),
            shader(expected)
        );
    };
    check(
        "return vec4(Texel(tex, uv).rgb, 1.0);",
        "1.0",
        float(),
        "float value = 0.4;\n    return vec4(Texel(tex, uv).rgb, value);",
    );
    // Never reuse a name the shader already has.
    check(
        "float value = uv.x;\n    return vec4(c.rgb * value, 1.0);",
        "1.0",
        float(),
        "float value = uv.x;\n    float value2 = 0.4;\n    return vec4(c.rgb * value, value2);",
    );
    // One constant that feeds another operation keeps its own card too.
    let mut sine = single("sin", "out");
    sine["nodes"][0]["links"] = json!({"angle":{"from":"draft-f","output":"out"}});
    sine["nodes"]
        .as_array_mut()
        .unwrap()
        .push(float()["nodes"][0].clone());
    check(
        "return vec4(c.rgb, 1.0);",
        "1.0",
        sine,
        "float value = 0.4;\n    return vec4(c.rgb, sin(value));",
    );
    // A local already has an editable card.
    check(
        "float gain = 1.0;\n    return c * gain;",
        "1.0",
        float(),
        "float gain = 0.4;\n    return c * gain;",
    );
    // Nothing can go in front of these, so they take no wire.
    for body in [
        "if (uv.x > 0.5) return vec4(c.rgb, 1.0);\n    return c;",
        "for (float i = 0.0; i < 1.0; i += 0.5) c.r += 0.1;\n    return c;",
        "const vec3 tint = vec3(0.5, 1.0, 0.0);\n    return vec4(tint, c.a);",
    ] {
        assert!(apply(&shader(body), "1.0", float()).is_err(), "{body}");
    }
}

/// `source` after wiring a Float Constant of `value` in place of `old`, in a
/// statement that starts with `statement`.
fn with_constant(source: &str, statement: &str, old: &str, value: &str) -> String {
    let at = source.rfind(statement).unwrap();
    let mut rest = source[at..].to_owned();
    let used = rest.find(old).unwrap();
    rest.replace_range(used..used + old.len(), "value");
    format!("{}float value = {value};\n    {rest}", &source[..at])
}
