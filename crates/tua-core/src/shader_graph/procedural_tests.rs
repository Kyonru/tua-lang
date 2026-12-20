use super::{spatial::probe, *};

#[test]
fn nested_noise_dependencies_preserve_custom_helpers_and_share_exact_definitions() {
    let source = "float tuaSimpleNoise(vec2 p){return 0.7;}\nvec4 effect(vec4 c, Image t, vec2 coords, vec2 sc){float m = 0.43; return vec4(0.25, m, 0.75, 1.0);}";
    let first = apply(source, "0.25", single("fBMNoise", "out")).unwrap();
    assert!(first.starts_with("float tuaSimpleNoise(vec2 p){return 0.7;}"));
    assert!(first.contains("tuaSimpleNoise2(cell)"));
    let next = apply(&first, "0.75", single("gradientNoise", "out")).unwrap();
    assert_eq!(next.matches("float tuaGradientNoise").count(), 1);
    assert_eq!(next.matches("float tuaSimpleNoise2").count(), 1);
    assert!(next.contains("tuaGradientNoise(coords, 8.0)"));
    let edited = next.replace("4093.0", "23.0");
    let graph = shader_graph(&edited, None).unwrap();
    assert!(!graph
        .nodes
        .iter()
        .any(|n| n.function.as_ref().is_some_and(|f| f.operation.is_some())));
    let fresh = apply(&edited, "0.43", single("fBMNoise", "out")).unwrap();
    assert!(fresh.contains("uv * 23.0") && fresh.contains("tuaFBMNoise2(coords, 8.0)"));
}

#[test]
fn truchet_ports_reopen_from_the_same_call_and_bind_position_by_signature() {
    for (i, port) in ["tileuv", "index", "mask"].into_iter().enumerate() {
        let (source, target) = fixture(if i == 0 { "vec2" } else { "float" }, "pixel");
        let shader = apply(
            &source.replace("vec2 uv", "vec2 coords"),
            target,
            single("truchetTiles", port),
        )
        .unwrap();
        assert_eq!(shader.matches("tuaTruchetTiles(coords,").count(), 1);
        let graph = shader_graph(&shader, None).unwrap();
        assert!(graph
            .nodes
            .iter()
            .any(|n| n.result_source.is_some_and(|(call, result)| result == i
                && graph.nodes[call].callee.is_some_and(|d| graph.nodes[d]
                    .function
                    .as_ref()
                    .unwrap()
                    .operation
                    == Some("truchetTiles")))));
    }
}

pub(super) fn fixtures(out: &mut String) {
    patterns(out);
    halftone(out);
    probe(
        out,
        "simpleNoise",
        "out",
        json!({}),
        "vec2(1.0, 0.0)",
        &[268.0 / 289.0],
    );
    probe(
        out,
        "gradientNoise",
        "out",
        json!({"scale":"2.0"}),
        "vec2(0.25, 0.0)",
        &[134.0 / 289.0],
    );
    probe(
        out,
        "fBMNoise",
        "out",
        json!({"scale":"2.0"}),
        "vec2(0.5)",
        &[(213.0 * 8.0 + 86.0 * 4.0 + 257.0 * 2.0 + 276.0) / (15.0 * 289.0)],
    );
    probe(
        out,
        "ripple",
        "out",
        json!({"time":"1.57079633","freq":"0.0","amp":"0.3"}),
        "vec2(0.1, 0.6)",
        &[0.4, 0.6],
    );
    probe(
        out,
        "checkerboard",
        "out",
        json!({"scale":"2.0"}),
        "vec2(-0.25, 0.25)",
        &[1.0],
    );
    probe(
        out,
        "voronoiCells",
        "out",
        json!({"scale":"0.0"}),
        "vec2(0.0)",
        &[50.0 / 289.0],
    );
    for (mode, center) in [
        ("0.0", "vec2(0.5)"),
        ("1.0", "vec2(0.5, 0.28867513)"),
        ("2.0", "vec2(0.0)"),
    ] {
        probe(
            out,
            "truchetTiles",
            "tileuv",
            json!({"size":"1.0","tilemode":mode}),
            center,
            &[0.5, 0.5],
        );
    }
    let options = json!({"rotate":"0.0","reflect":"0.0","variants":"2.0","size":"1.0","seed":"0.0","time":"2.0","scroll":"0.25 0.0"});
    probe(
        out,
        "truchetTiles",
        "mask",
        options.clone(),
        "vec2(0.0)",
        &[1.0],
    );
    probe(
        out,
        "truchetTiles",
        "tileuv",
        options.clone(),
        "vec2(0.75, 0.5)",
        &[0.25, 0.5],
    );
    probe(
        out,
        "truchetTiles",
        "index",
        options,
        "vec2(0.75, 0.5)",
        &[1.0],
    );
}

fn patterns(out: &mut String) {
    // At quarter-period, the sine and the upper circular arc peak at
    // half amplitude. The zigzag reaches full amplitude at half-period.
    for (id, peak) in [
        ("patternZigZag", "vec2(0.25, 0.1)"),
        ("patternSineWaves", "vec2(0.125, 0.05)"),
        ("patternRoundWaves", "vec2(0.125, 0.05)"),
    ] {
        probe(out, id, "out", json!({}), peak, &[1.0]);
        probe(
            out,
            id,
            "out",
            json!({"wavelength":"0.0", "amplitude":"0.0"}),
            "vec2(-0.3, 0.1)",
            &[0.0],
        );
        // At 9 pixels across, each pixel spans ten periods. 25% of
        // each period is bright regardless of the sample's phase.
        probe(
            out,
            id,
            "out",
            json!({"amplitude":"0.0","widths":"0.002777778 0.008333333"}),
            "coord",
            &[0.25],
        );
    }
    probe(
        out,
        "patternDots",
        "out",
        json!({}),
        "vec2(-0.1, -0.2)",
        &[1.0],
    );
    probe(
        out,
        "patternDots",
        "out",
        json!({"offset":"0.0"}),
        "vec2(-0.1, -0.2)",
        &[0.0],
    );
    probe(
        out,
        "patternDots",
        "out",
        json!({"spacing":"0.01 0.01","radius":"0.0025"}),
        "coord",
        &[std::f64::consts::PI / 16.0],
    );
    probe(
        out,
        "patternSpiral",
        "out",
        json!({}),
        "vec2(0.0, 0.05)",
        &[1.0],
    );
    probe(
        out,
        "patternSpiral",
        "out",
        json!({}),
        "vec2(0.0, -0.05)",
        &[0.0],
    );
    probe(
        out,
        "patternWhirl",
        "out",
        json!({"whirl":"-90.0"}),
        "vec2(1.0, 0.0)",
        &[0.0],
    );
    probe(
        out,
        "patternWhirl",
        "out",
        json!({"whirl":"-60.0"}),
        "vec2(1.0, 0.0)",
        &[1.0],
    );
}

fn halftone(out: &mut String) {
    for (mode, at26, at30) in [("0.0", 0.0, 1.0), ("1.0", 1.0, 1.0), ("2.0", 0.0, 0.0)] {
        // The three threshold profiles disagree at these diagonal samples.
        let values = json!({"offset":"1.0 0.0","mode":mode});
        probe(
            out,
            "halftoneMono",
            "out",
            values.clone(),
            "vec2(0.26)",
            &[at26],
        );
        probe(out, "halftoneMono", "out", values, "vec2(0.3)", &[at30]);
        // At (0.5, 0), the two smooth-mode dot centers are equidistant.
        // The same point lies outside both the circle and the square.
        let edge = if mode == "1.0" { 0.5 } else { 1.0 };
        for (r, g, b, rgb) in [
            ("0.1 0.0", "0.2 0.0", "0.1 0.1", [0.0, edge, 1.0, 0.42]),
            ("0.1 0.1", "0.1 0.0", "0.2 0.0", [1.0, 0.0, edge, 0.42]),
            ("0.2 0.0", "0.1 0.1", "0.1 0.0", [edge, 1.0, 0.0, 0.42]),
        ] {
            probe(
                out,
                "halftoneColor",
                "out",
                json!({"color":"0.5 0.5 0.5 0.42", "offsetr":r,"offsetg":g,"offsetb":b,"mode":mode}),
                "vec2(0.1, 0.0)",
                &rgb,
            );
        }
    }
    for options in [
        json!({"base":"0.37","offset":"0.0 0.0"}),
        json!({"base":"0.37","scale":"0.0"}),
        json!({"base":"0.37","scale":"16.0"}),
    ] {
        probe(out, "halftoneMono", "out", options, "coord", &[0.37]);
    }
    probe(
        out,
        "halftoneColor",
        "out",
        json!({"color":"0.0 1.0 0.5 0.25","offsetb":"0.2 0.0","scale":"2.0"}),
        "vec2(0.1, 0.0)",
        &[0.0, 1.0, 0.0, 0.25],
    );
}

#[test]
fn halftone_wire_insertion_preserves_one_sample_and_checks_the_mono_dependency() {
    let shader = PIXEL.replace("Texel(t, /* keep */ uv) * c", "/* keep */ Texel(t, uv)");
    let source = insert(&shader, "Texel(t, uv)", "halftoneColor").unwrap();
    assert_eq!(source.matches("Texel(").count(), 1);
    assert_eq!(source.matches("float tuaHalftoneMono(").count(), 1);
    assert!(source.contains("/* keep */ tuaHalftoneColor(Texel(t, uv), uv,"));
    for (shader, expected) in [(&source, true), (&source.replace("3.12", "4.0"), false)] {
        let graph = shader_graph(shader, None).unwrap();
        for id in ["halftoneMono", "halftoneColor"] {
            assert_eq!(
                graph
                    .nodes
                    .iter()
                    .any(|n| n.function.as_ref().is_some_and(|f| f.operation == Some(id))),
                expected
            );
        }
    }
}

#[test]
fn screen_print_reopens_with_editable_density_and_exact_catalog_helpers() {
    let source = include_str!("../../../../examples/features/src/assets/screen-print.glsl");
    let graph = shader_graph(source, None).unwrap();
    assert!(!graph.incomplete && !graph.truncated);
    let operations = graph
        .nodes
        .iter()
        .filter_map(|n| {
            n.socket?;
            graph.nodes[n.callee?].function.as_ref()?.operation
        })
        .collect::<Vec<_>>();
    for id in [
        "gradientNoise",
        "ripple",
        "patternSineWaves",
        "halftoneColor",
    ] {
        assert!(operations.contains(&id), "{id}");
    }
    let mut edit = single("float", "out");
    edit["nodes"][0]["values"] = json!({"value":"1.5"});
    assert_eq!(
        apply(source, "0.75", edit).unwrap(),
        with_constant(source, "vec4 dots", "0.75", "1.5")
    );
}
