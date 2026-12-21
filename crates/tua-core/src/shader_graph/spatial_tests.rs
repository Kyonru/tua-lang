use super::*;
use std::fmt::Write;

// Feed off-center coordinates through the actual graph edit. The generated
// effect signature uses noncanonical names to exercise positional binding.
pub(super) fn probe(
    out: &mut String,
    id: &str,
    result: &str,
    values: Value,
    uv: &str,
    expected: &[f64],
) {
    let operation = operations().iter().find(|op| op.id == id).unwrap();
    let port = operation.outputs.iter().find(|p| p.id == result).unwrap();
    let (source, operand) = probe_fixture(port.ty, "pixel");
    let source = source
        .replace("Image t, vec2 uv", "Image sheet, vec2 coord")
        .replace("{return", &format!("{{coord = {uv}; return"));
    let mut chain = single(id, result);
    chain["nodes"][0]["values"] = values;
    let shader = apply(&source, &operand, chain).unwrap_or_else(|e| panic!("{id}: {e}"));
    let graph = shader_graph(&shader, None).unwrap();
    assert!(
        graph.nodes.iter().any(|n| n.socket.is_some()
            && n.callee
                .and_then(|i| graph.nodes[i].function.as_ref())
                .is_some_and(|f| f.operation == Some(id))),
        "{shader}"
    );
    let channels = expected
        .iter()
        .map(f64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(out, "  {{'{id}.{result}', {{{channels}}}, [[{shader}]]}},").unwrap();
}

pub(super) fn fixtures(out: &mut String) {
    effects(out);
    sheets(out);
    screens(out);
    depth(out);
    let corner = "vec2(0.25, 0.75)";
    for (id, result, values, expected) in [
        ("tilingOffset", "out", json!({}), [0.25, 0.75]),
        (
            "rotateUV",
            "out",
            json!({"angle":"1.57079633"}),
            [0.25, 0.25],
        ),
        (
            "twirlUV",
            "out",
            json!({"strength":"5.363034"}),
            [0.25, 0.25],
        ),
        (
            "polarCoordinates",
            "out",
            json!({}),
            [std::f64::consts::FRAC_1_SQRT_2, 0.875],
        ),
        ("zoomUV", "out", json!({"zoom":"0.0"}), [0.5, 0.5]),
        ("flipUV", "flipx", json!({}), [0.75, 0.75]),
        ("flipUV", "flipy", json!({}), [0.25, 0.25]),
        ("flipUV", "flipxy", json!({}), [0.75, 0.25]),
    ] {
        probe(out, id, result, values, corner, &expected);
    }
    probe(
        out,
        "polarCoordinates",
        "out",
        json!({}),
        "vec2(0.5)",
        &[0.0, 0.5],
    );
}

#[test]
fn spatial_results_reparse_with_their_operation_and_stage_bindings() {
    fixtures(&mut String::new());
    let source = PIXEL.replace("uv", "coords");
    let one = insert(&source, "coords", "rotateUV").unwrap();
    let two = insert(&one, "coords", "rotateUV").unwrap();
    assert_eq!(two.matches("vec2 tuaRotateUV(").count(), 1);
    assert!(two.contains("/* keep */ tuaRotateUV(tuaRotateUV(coords, 0.5), 0.5)"));
}

fn sheets(out: &mut String) {
    let quad = || json!({"quad": "0.25 0.5 0.5 0.25"});
    let (p, outside) = ("vec2(0.5, 0.625)", "vec2(1.5, -0.5)");
    probe(out, "spriteUV", "out", quad(), p, &[0.5, 0.5]);
    probe(out, "sheetUV", "uv", quad(), "vec2(0.5, 1.0)", &[0.5, 0.75]);
    probe(out, "sheetUV", "mask", quad(), "vec2(0.5, 1.0)", &[1.0]);
    // A point outside the sprite stays on its edge and clears the mask.
    probe(out, "sheetUV", "uv", quad(), outside, &[0.75, 0.5]);
    probe(out, "sheetUV", "mask", quad(), outside, &[0.0]);
    // LÖVE reads zeros until the game sends a quad. That is the whole image.
    let unsent = || json!({"quad": "0.0 0.0 0.0 0.0"});
    probe(out, "spriteUV", "out", unsent(), p, &[0.5, 0.625]);
    probe(out, "sheetUV", "uv", unsent(), p, &[0.5, 0.625]);
}

// The parts of CRT Screen, Normal Map Light and Image Distort as nodes.
fn screens(out: &mut String) {
    let curve = || json!({"curvature": "1.0"});
    probe(
        out,
        "curvedUV",
        "uv",
        curve(),
        "vec2(0.75)",
        &[0.8125, 0.8125],
    );
    probe(out, "curvedUV", "mask", curve(), "vec2(0.75)", &[1.0]);
    probe(out, "curvedUV", "mask", curve(), "vec2(1.0, 0.5)", &[0.0]);
    let soft = json!({"curvature": "0.0", "soft": "1.0"});
    probe(out, "curvedUV", "mask", soft, "vec2(0.75, 0.5)", &[0.5]);
    // A fixed coordinate has no width, so the lines always show.
    let lines = |count: &str| json!({ "lines": count });
    probe(
        out,
        "scanlines",
        "out",
        lines("80.0"),
        "vec2(0.75, 0.5)",
        &[0.65, 0.65, 0.65, 1.0],
    );
    probe(
        out,
        "scanlines",
        "out",
        lines("2.0"),
        "vec2(0.5, 0.25)",
        &[1.0; 4],
    );
    let push = json!({"push": "1.0 0.5 0.5 0.5", "strength": "0.2"});
    probe(
        out,
        "distortionUV",
        "out",
        push,
        "vec2(0.75, 0.5)",
        &[0.85, 0.5],
    );
    // A normal facing away from the light leaves only the ambient light.
    let away = json!({"normal": "1.0 0.5 0.5 1.0"});
    probe(
        out,
        "normalLight",
        "out",
        away,
        "vec2(0.75, 0.5)",
        &[0.3, 0.3, 0.3, 1.0],
    );
    // A normal facing the light, which is up and to the left.
    let (x, y, height) = (-0.45_f64, -0.25_f64, 0.3_f64);
    let diffuse = -x / (x * x + y * y + height * height).sqrt();
    let t = (x * x + y * y).sqrt() / 0.9;
    let fade = 1.0 - t * t * (3.0 - 2.0 * t);
    let lit = |light: f64| 0.3 + fade * light * diffuse;
    let facing = json!({"normal": "0.0 0.5 0.5 1.0"});
    probe(
        out,
        "normalLight",
        "out",
        facing,
        "vec2(0.75, 0.5)",
        &[lit(1.0), lit(0.9), lit(0.7), 1.0],
    );
}

fn effects(out: &mut String) {
    let p = "vec2(0.75, 0.5)";
    probe(out, "centeredUV", "centered", json!({}), p, &[0.25, 0.0]);
    probe(out, "centeredUV", "dist", json!({}), p, &[0.25]);
    probe(
        out,
        "fresnel2D",
        "out",
        json!({"intensity":"0.5"}),
        p,
        &[0.125],
    );
    probe(
        out,
        "textureStrength",
        "out",
        json!({"strength":"0.45"}),
        p,
        &[0.45, 0.45, 0.45, 1.0],
    );
    probe(
        out,
        "opacity2D",
        "out",
        json!({"opacity":"0.375"}),
        p,
        &[1.0, 1.0, 1.0, 0.375],
    );
    probe(
        out,
        "vignette",
        "out",
        json!({"soft":"1.0"}),
        "vec2(0.0)",
        &[0.2, 0.2, 0.2, 1.0],
    );
    probe(
        out,
        "dissolve2D",
        "out",
        json!({}),
        "vec2(0.0)",
        &[1.0, 1.0, 1.0, 0.0],
    );
    probe(
        out,
        "waveDistort",
        "out",
        json!({"freq":"0.0","amp":"0.2"}),
        p,
        &[0.75, 0.57],
    );
    probe(
        out,
        "waterNoiseUV",
        "out",
        json!({"noisew":"100.0","spritew":"200.0","time":"1.0"}),
        p,
        &[0.6, 0.1],
    );
    probe(
        out,
        "waterDisplaceV2",
        "out",
        json!({"amp":"0.2"}),
        p,
        &[0.60858, 0.35858],
    );
    probe(
        out,
        "waterDisplace",
        "out",
        json!({"amp":"0.1","scale":"4.0"}),
        "vec2(0.25,0.5)",
        &[0.15 + 0.2 * 232.0 / 251.0, 0.4 + 0.2 * 172.0 / 251.0],
    );
    for id in [
        "outline2D",
        "maskedWaterDisplace",
        "chromaticAberration",
        "hitFlash",
    ] {
        probe(out, id, "out", json!({}), p, &[1.0; 4]);
    }
}

#[test]
fn edited_water_dependency_and_versioned_name_stay_distinct() {
    let first = insert(PIXEL, "c", "maskedWaterDisplace").unwrap();
    let edited = first.replace("0.73", "0.82");
    assert!(insert(&edited, "c", "maskedWaterDisplace").is_err());
    let (definitions, _) = edited.split_once("vec4 effect").unwrap();
    let next = insert(&format!("{definitions}{PIXEL}"), "c", "maskedWaterDisplace").unwrap();
    assert!(next.contains("0.82"));
    assert!(next.contains("vec2 sampleUV = tuaWaterDisplace2("));
    assert!(next.contains("tuaMaskedWaterDisplace2(c, uv,"));
    let v2 = insert(&PIXEL.replace("uv", "coords"), "coords", "waterDisplaceV2").unwrap();
    let next = insert(&v2, "coords", "waterDisplaceV2").unwrap();
    assert_eq!(next.matches("vec2 tuaWaterDisplaceV2(").count(), 1);
}

fn depth(out: &mut String) {
    let p = "vec2(0.75, 0.5)";
    let outside = "vec2(1.5, -0.25)";
    probe(
        out,
        "spriteTextureSample",
        "out",
        json!({"mask":"0.4"}),
        outside,
        &[1.0, 1.0, 1.0, 0.4],
    );
    probe(
        out,
        "billboardUV",
        "uv",
        json!({}),
        p,
        &[0.5 + 0.25 / 1.0315, 0.5],
    );
    probe(out, "billboardUV", "depth", json!({}), p, &[0.57]);
    probe(out, "billboardUV", "mask", json!({}), outside, &[0.0]);
    let parallax = json!({"height":"1.0","strength":"0.4"});
    probe(out, "parallaxUV", "uv", parallax.clone(), p, &[0.8, 0.464]);
    probe(out, "parallaxUV", "offset", parallax, p, &[0.05, 0.0]);
    probe(
        out,
        "fakeDepthShade",
        "out",
        json!({"mask":"0.25","ambient":"0.2","lightamt":"0.4"}),
        p,
        &[0.48284, 0.48284, 0.48284, 0.25],
    );
    probe(
        out,
        "billboardShadow",
        "rgba",
        json!({"mask":"0.5"}),
        p,
        &[0.0, 0.0, 0.0, 0.21],
    );
    probe(out, "billboardShadow", "mask", json!({}), outside, &[0.0]);
    let grid = json!({"columns":"3.0","rows":"2.0","slice":"4.0"});
    probe(
        out,
        "atlasSliceUV",
        "uv",
        grid.clone(),
        p,
        &[1.75 / 3.0, 0.75],
    );
    probe(out, "atlasSliceUV", "depth", grid.clone(), p, &[0.8]);
    probe(out, "atlasSliceUV", "mask", grid, outside, &[0.0]);
    probe(
        out,
        "atlasSliceUV",
        "depth",
        json!({"columns":"0.0","rows":"0.0","slice":"99.0"}),
        p,
        &[0.0],
    );
    probe(
        out,
        "stackedSpriteSample",
        "rgba",
        json!({}),
        outside,
        &[0.0; 4],
    );
    probe(
        out,
        "stackedSpriteSample",
        "mask",
        json!({}),
        outside,
        &[0.0],
    );
    probe(
        out,
        "stackedSpriteSample",
        "depth",
        json!({"layers":"1.0"}),
        p,
        &[0.0],
    );
}

#[test]
fn atlas_and_sprite_keep_separate_image_bindings() {
    let src = format!("extern Image tiles;\n{PIXEL}");
    let graph = shader_graph(&src, None).unwrap();
    let tiles = graph
        .nodes
        .iter()
        .find(|n| n.uniform.as_ref().is_some_and(|u| u.name == "tiles"))
        .unwrap();
    let mut chain = single("stackedSpriteSample", "rgba");
    chain["nodes"][0]["links"]["atlas"] = json!({"from":tiles.id,"output":"out"});
    let result = apply(&src, "c", chain).unwrap();
    assert!(result.contains("tuaStackedSpriteSample(tiles, uv,"));
    assert!(result.contains("Texel(t, /* keep */ uv) * tuaWire"));
    assert_eq!(result.matches("tuaStackedSpriteSample(").count(), 2);
}

#[test]
fn billboard_example_reopens_with_independent_mask_and_depth() {
    let source = include_str!("../../../../examples/features/src/assets/billboard.glsl");
    let graph = shader_graph(source, None).unwrap();
    let calls = graph
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(index, n)| {
            n.socket?;
            Some((graph.nodes[n.callee?].function.as_ref()?.operation?, index))
        })
        .collect::<Vec<_>>();
    assert_eq!(
        calls.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
        [
            "rotateUV",
            "billboardUV",
            "spriteTextureSample",
            "opacity2D"
        ]
    );
    for (i, name) in ["projected", "visible", "depth"].into_iter().enumerate() {
        assert!(
            graph
                .nodes
                .iter()
                .any(|n| n.result_source == Some((calls[1].1, i))
                    && &source[n.bytes.clone()] == name),
            "{name}"
        );
    }
    assert_eq!(
        apply(source, "0.85", single("float", "out")).unwrap(),
        with_constant(source, "vec4 faded", "0.85", "0.0")
    );
}

#[test]
fn exact_sampler_calls_retain_connectable_outputs_after_reopening() {
    for id in [
        "spriteTextureSample",
        "outline2D",
        "maskedWaterDisplace",
        "chromaticAberration",
    ] {
        let (source, target) = fixture("vec4", "pixel");
        let shader = apply(&source, target, single(id, "out")).unwrap();
        let graph = shader_graph(&shader, None).unwrap();
        let call = graph
            .nodes
            .iter()
            .find(|n| {
                n.callee
                    .and_then(|i| graph.nodes[i].function.as_ref())
                    .is_some_and(|f| f.operation == Some(id))
            })
            .unwrap();
        assert!(call.socket.is_some_and(|s| s.input), "{id}");
        let wrapped = insert(&shader, &shader[call.bytes.clone()], "opacity2D").unwrap();
        assert!(wrapped.contains("return tuaOpacity2D(tua"), "{wrapped}");
    }
}
