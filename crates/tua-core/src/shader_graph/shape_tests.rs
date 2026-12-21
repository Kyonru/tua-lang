use super::*;

#[test]
fn pixel_family_reuses_helpers_without_rewriting_shared_name_prefixes() {
    for (operation, helper, dependency) in [
        ("pixelPointGrid", "PixelPointGrid", "PixelPoint"),
        ("pixelRays", "PixelRays", "PixelRay"),
        ("pixelLines", "PixelLines", "PixelLine"),
    ] {
        let source = format!("float tua{dependency}(float user) {{ return user; }}\nvec4 effect(vec4 c, Image t, vec2 pos, vec2 sc) {{ return vec4(0.21, 0.31, 0.41, 1.0); }}");
        let once = apply(&source, "0.21", single(operation, "out")).unwrap();
        assert!(
            once.contains(&format!("float tua{helper}(vec2 uv,")),
            "{once}"
        );
        assert!(once.contains(&format!("return tua{dependency}2(uv,")));
        assert!(once.contains(&format!("tua{helper}(pos,")));
        let twice = apply(&once, "0.31", single(operation, "out")).unwrap();
        assert_eq!(twice.matches(&format!("float tua{helper}(")).count(), 1);
        assert_eq!(
            twice.matches(&format!("float tua{dependency}2(")).count(),
            1
        );
        assert!(twice.starts_with(source.split_once('\n').unwrap().0));
        let graph = shader_graph(&twice, None).unwrap();
        assert_eq!(
            graph
                .nodes
                .iter()
                .filter(|n| n.callee.is_some_and(|i| graph.nodes[i]
                    .function
                    .as_ref()
                    .unwrap()
                    .operation
                    == Some(operation)))
                .count(),
            2
        );
    }
}

// Check signed distances in the shader before the normalized canvas
// can turn a negative inside value into the same black as a boundary.
pub(super) fn fixtures(out: &mut String) {
    use super::math::check;
    check(
        out,
        "sDFBoolean",
        "
        float i;
        float d;
        float u = tuaSDFBoolean(-0.3, 0.2, i, d);
        bool first = u == -0.3 && i == 0.2 && d == -0.2;
        u = tuaSDFBoolean(-0.2, -0.3, i, d);
        return first && u == -0.3 && i == -0.2 && d == 0.3;",
    );
    check(
        out,
        "sDFSoftBoolean",
        "
        float i;
        float d;
        float u = tuaSDFSoftBoolean(0.0, 0.0, 0.4, i, d);
        bool rounded = u == -0.1 && i == 0.1 && d == 0.1;
        u = tuaSDFSoftBoolean(-0.2, 0.2, 0.4, i, d);
        bool cut = u == -0.2 && i == 0.2 && abs(d + 0.1) < 0.00001;
        u = tuaSDFSoftBoolean(-0.25, -0.15, 0.4, i, d);
        bool blend = abs(u + 0.30625) < 0.00001 && abs(i + 0.09375) < 0.00001 && d == 0.15;
        u = tuaSDFSoftBoolean(-0.2, -0.2, 0.0, i, d);
        return rounded && cut && blend && u == -0.2 && i == -0.2 && d == 0.2;",
    );
    check(
        out,
        "sDFLine",
        "
        return abs(tuaSDFLine(vec2(0.3, 0.9), 0.3, 0.2) + 0.1) < 0.00001
            && abs(tuaSDFLine(vec2(0.4, 0.0), 0.3, 0.2)) < 0.00001
            && tuaSDFLine(vec2(0.5), 0.3, 0.2) > 0.09;",
    );
    check(
        out,
        "sDFCircle",
        "
        vec2 c = vec2(0.5, 0.25);
        return tuaSDFCircle(c, c, 0.25) == -0.25
            && tuaSDFCircle(vec2(0.75, 0.25), c, 0.25) == 0.0
            && abs(tuaSDFCircle(c + vec2(0.3, 0.4), c, 0.25) - 0.25) < 0.00001;",
    );
    check(
        out,
        "sDFRect",
        "
        vec2 c = vec2(0.0);
        return tuaSDFRect(c, c, 0.5, 0.25, 0.0) == -0.125
            && tuaSDFRect(vec2(0.25, 0.125), c, 0.5, 0.25, 0.0) == 0.0
            && abs(tuaSDFRect(vec2(0.28, 0.165), c, 0.5, 0.25, 0.05)) < 0.00001;",
    );
    check(
        out,
        "sDFPolygon",
        "
        vec2 c = vec2(0.0);
        return tuaSDFPolygon(c, c, 0.25, 6.0, 0.0) == -0.25
            && abs(tuaSDFPolygon(vec2(0.25, 0.0), c, 0.25, 6.0, 0.0)) < 0.00001
            && abs(tuaSDFPolygon(vec2(0.28, 0.29), c, 0.25, 4.0, 0.05)) < 0.00001
            && abs(tuaSDFPolygon(vec2(-0.25, 0.0), c, 0.25, 0.0, 0.0)) < 0.00001;",
    );
    check(
        out,
        "sDFSample",
        "
        return tuaSDFSample(-0.1, 0.0) == 1.0 && tuaSDFSample(0.2, 0.0) == 0.0
            && tuaSDFSample(0.2, 0.2) == 0.5;",
    );
    check(
        out,
        "sDFSampleStrip",
        "
        return tuaSDFSampleStrip(0.0, -0.01, 0.01) == 1.0
            && tuaSDFSampleStrip(0.0, 0.0, 0.0) == 0.0
            && tuaSDFSampleStrip(0.05, -0.02, 0.02) == 0.0;",
    );
}

#[test]
fn shape_and_sampler_reopen_as_separate_editable_calls() {
    let (source, target) = fixture("float", "pixel");
    for (shape, title) in [
        ("sDFCircle", "Circle"),
        ("sDFRect", "Rect"),
        ("sDFPolygon", "Polygon"),
        ("sDFLine", "Line"),
    ] {
        let request = json!({"root":{"from":"draft-fill","output":"out"},"nodes":[
            {"id":"draft-shape","operation":shape},
            {"id":"draft-fill","operation":"sDFSampleStrip","links":{"sdf":{"from":"draft-shape","output":"out"}}}
        ]});
        let src = source.replace("vec2 uv", "vec2 texcoord");
        let shader = apply(&src, target, request).unwrap();
        assert!(
            shader.contains(&format!("tuaSDFSampleStrip(tuaSDF{title}(texcoord,")),
            "{shader}"
        );
        let graph = shader_graph(&shader, None).unwrap();
        for id in [shape, "sDFSampleStrip"] {
            assert!(
                graph.nodes.iter().any(|n| n.socket.is_some_and(|p| p.input)
                    && n.callee.is_some_and(|i| graph.nodes[i]
                        .function
                        .as_ref()
                        .unwrap()
                        .operation
                        == Some(id))),
                "{id}"
            );
        }
    }
}

#[test]
fn boolean_fanout_binds_three_results_once_and_recovers_the_selected_channels() {
    for (id, name) in [
        ("sDFBoolean", "tuaSDFBoolean"),
        ("sDFSoftBoolean", "tuaSDFSoftBoolean"),
    ] {
        let chain = json!({"root":{"from":"draft-rgb","output":"out"},"nodes":[
            {"id":"draft-dist","operation":id,"values":{"a":"-0.2","b":"0.3"}},
            {"id":"draft-rgb","operation":"combine4","links":{
                "r":{"from":"draft-dist","output":"union"},
                "g":{"from":"draft-dist","output":"intersect"},
                "b":{"from":"draft-dist","output":"diff"}
            }}
        ]});
        for stage in ["pixel", "vertex"] {
            let (src, target) = fixture("vec4", stage);
            let text = apply(&src, target, chain.clone()).unwrap();
            assert_eq!(
                text.matches(&format!("{name}(-0.2, 0.3,")).count(),
                1,
                "{text}"
            );
            let graph = shader_graph(&text, None).unwrap();
            let call = graph
                .nodes
                .iter()
                .position(|n| {
                    n.callee.is_some_and(|i| {
                        graph.nodes[i].function.as_ref().unwrap().operation == Some(id)
                    })
                })
                .unwrap();
            for index in 0..3 {
                assert!(
                    graph
                        .nodes
                        .iter()
                        .any(|n| n.result_source == Some((call, index)) && n.socket.is_some()),
                    "{id} {stage} channel {index}"
                );
            }
        }
    }
}

#[test]
fn eclipse_roundtrip_keeps_difference_wired_and_edits_only_the_moon_radius() {
    let source = include_str!("../../../../examples/features/src/assets/eclipse.glsl");
    let graph = shader_graph(source, None).unwrap();
    assert!(!graph.incomplete && !graph.truncated);
    let call = |id| {
        graph
            .nodes
            .iter()
            .position(|n| {
                n.socket.is_some()
                    && n.callee.is_some_and(|i| {
                        graph.nodes[i].function.as_ref().unwrap().operation == Some(id)
                    })
            })
            .unwrap_or_else(|| panic!("missing {id}"))
    };
    for id in [
        "sDFCircle",
        "sDFSample",
        "sDFSampleStrip",
        "pixelCircle",
        "pixelPointGrid",
    ] {
        call(id);
    }
    let boolean = call("sDFBoolean");
    assert!(graph
        .nodes
        .iter()
        .any(|n| n.result_source == Some((boolean, 2)) && &source[n.bytes.clone()] == "cut"));
    let mut req = single("float", "out");
    req["nodes"][0]["values"] = json!({"value":"0.18"});
    assert_eq!(
        apply(source, "0.268", req).unwrap(),
        with_constant(source, "float moon", "0.268", "0.18")
    );
}
