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
