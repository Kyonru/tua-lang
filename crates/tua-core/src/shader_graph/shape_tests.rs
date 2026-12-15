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
