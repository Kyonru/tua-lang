use super::*;
use crate::shader_graph::templates;

fn wrap(source: &str, key: &str, target: &str) -> Result<String, String> {
    let graph = shader_graph(source, None)?;
    let n = graph
        .nodes
        .iter()
        .find(|n| &source[n.bytes.clone()] == target && n.builtin.is_some())
        .unwrap();
    let patch = shader_graph_edit(
        source,
        &n.id,
        GraphAction::Template {
            mode: "wrapPreset",
            key,
        },
        None,
    )?;
    let mut result = source.to_owned();
    result.replace_range(patch.bytes, &patch.new_text);
    Ok(result)
}

#[test]
fn each_template_round_trips_with_typed_controls_and_repeated_samples() {
    let mut ids = std::collections::BTreeSet::new();
    for item in templates() {
        let key = item.op.id;
        assert!(ids.insert(key));
        let graph = shader_graph(&item.source, None).unwrap();
        assert!(!graph.incomplete && !graph.truncated, "{key}");
        let def = graph
            .nodes
            .iter()
            .position(|n| n.function.as_ref().is_some_and(|f| f.name == item.symbol))
            .unwrap();
        let signature = graph.nodes[def].function.as_ref().unwrap();
        assert_eq!(
            signature.inputs,
            item.op.inputs.iter().map(|p| p.label).collect::<Vec<_>>()
        );
        assert_eq!(
            signature.input_types,
            item.op.inputs.iter().map(|p| p.ty).collect::<Vec<_>>()
        );
        assert!(graph.nodes.iter().any(|n| n.callee == Some(def)), "{key}");
        if item.op.stage == "vertex" {
            continue;
        }
        let initial="vec4 effect(vec4 c, Image t, vec2 v, vec2 sc) {\r\n    return mix(Texel(t, /* first */ v), Texel(t, v), 0.25) * c;\r\n}";
        let first = wrap(initial, key, "Texel(t, /* first */ v)").unwrap();
        let twice = wrap(&first, key, "Texel(t, v)").unwrap();
        assert_eq!(
            twice.matches(&format!("vec4 {}(", item.symbol)).count(),
            1,
            "{key}"
        );
        assert_eq!(
            twice.matches(&format!("{}(t,", item.symbol)).count(),
            2,
            "{key}"
        );
        assert!(twice.contains("/* first */ v"));
        assert!(!twice.replace("\r\n", "").contains('\n'));
        let draft = apply(DRAFT, "vec4(0.25)", single(key, "out")).unwrap();
        assert!(draft.contains(&format!("{}(t, uv", item.symbol)), "{key}");
        for text in [&draft, &twice] {
            let parsed = shader_graph(text, None).unwrap();
            assert!(!parsed.incomplete && !parsed.truncated, "{key}");
        }
    }
}

#[test]
fn wave_binds_time_once_and_rejects_shadowed_and_conflicting_names() {
    let sample = "Texel(t, /* keep */ uv)";
    let src = format!("extern number time;\r\n{PIXEL}");
    let wrapped = wrap(&src, "sample:wave", sample).unwrap();
    assert_eq!(wrapped.matches("extern number time;").count(), 1);
    assert!(wrapped.contains("tuaPresetWave(t, /* keep */ uv, time, 0.025, 28.0, 1.6)"));
    assert!(wrapped.contains("(uv + time * speed) * freq"));
    assert!(wrapped.contains("0.35 * cos(phase.x)"));
    for invalid in [
        src.replace("number", "vec2"),
        src.replace("return", "float time = 1.0; return"),
        format!("float tuaPresetWave;\n{src}"),
    ] {
        assert!(wrap(&invalid, "sample:wave", sample).is_err());
    }
    let mut req = single("sample:hit-flash", "out");
    req["nodes"][0]["values"] = json!({"flashcolor":"0.1 0.2 0.3 0.4","strength":"0.25"});
    assert!(apply(DRAFT, "vec4(0.25)", req)
        .unwrap()
        .contains("vec4(0.1, 0.2, 0.3, 0.4), 0.25)"));
}
const DRAFT: &str = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {return vec4(0.25);}";

#[test]
fn vertex_wave_insertion_keeps_the_pixel_stage_and_refuses_a_second_position() {
    let insert = |src: &str| {
        shader_graph_edit(
            src,
            "",
            GraphAction::Template {
                mode: "insertStage",
                key: "sample:vertex-wave",
            },
            None,
        )
    };
    let patch = insert(PIXEL).unwrap();
    assert_eq!(patch.bytes, PIXEL.len()..PIXEL.len());
    assert!(!patch.new_text.contains("vec4 effect("));
    assert!(patch
        .new_text
        .contains("transformProjection * tuaPresetVertexWave(vertex, time, 12.0, 0.035)"));
    assert!(insert(&format!("{PIXEL}{}", patch.new_text)).is_err());
    assert!(insert(VERTEX).is_err());
}

#[test]
fn noise_water_requires_an_independent_image_and_preserves_an_existing_binding() {
    let sample = "Texel(t, /* keep */ uv)";
    let key = "sample:texture-noise-water";
    let source = format!("extern Image noiseTexture;\r\n{PIXEL}");
    let changed = wrap(&source, key, sample).unwrap();
    assert_eq!(changed.matches("extern Image noiseTexture;").count(), 1);
    assert!(changed.contains("time, 0.05, 0.05, noiseTexture, 64.0, 65.0)"));
    assert!(wrap(
        &source.replace("Image noiseTexture", "number noiseTexture"),
        key,
        sample
    )
    .is_err());
    assert!(wrap(
        &source.replace("return", "float noiseTexture = 0.0; return"),
        key,
        sample
    )
    .is_err());
}

#[test]
fn bloom_declares_one_pass_direction_and_reuses_it() {
    let sample = "Texel(t, /* keep */ uv)";
    let key = "sample:bloom";
    let declaration = "extern vec2 passDirection;";
    let changed = wrap(PIXEL, key, sample).unwrap();
    assert_eq!(changed.matches(declaration).count(), 1);
    assert!(
        changed.contains("uv, passDirection, 0.6, 8.0, 2.0)"),
        "{changed}"
    );
    let bound = wrap(&format!("{declaration}\n{PIXEL}"), key, sample).unwrap();
    assert_eq!(bound.matches(declaration).count(), 1);
    // The example game uses the preset as it is.
    let example = include_str!("../../../../examples/features/src/assets/bloom.glsl");
    let bloom = templates().iter().find(|t| t.op.id == key).unwrap();
    assert_eq!(example, bloom.source);
    let other = format!("extern number passDirection;\n{PIXEL}");
    assert!(wrap(&other, key, sample).is_err());
}

#[test]
fn reset_is_local_preserves_comments_and_skips_connected_controls() {
    let key = "sample:hit-flash";
    let initial="vec4 effect(vec4 c, Image t, vec2 v, vec2 sc) {return mix(Texel(t,v), Texel(t, v), 0.25);}";
    let once = wrap(initial, key, "Texel(t,v)").unwrap();
    let twice = wrap(&once, key, "Texel(t, v)").unwrap();
    let custom = twice.replace(
        "1.0, 1.0, 1.0, 1.0), 0.65",
        "0.2, /* G */ 0.3, 0.4, 0.5), v.x",
    );
    let graph = shader_graph(&custom, None).unwrap();
    let last = graph
        .nodes
        .iter()
        .rfind(|n| n.callee.is_some() && custom[n.bytes.clone()].starts_with("tuaPresetHitFlash("))
        .unwrap();
    let reset = |src| {
        shader_graph_edit(
            src,
            &last.id,
            GraphAction::Template {
                mode: "resetPreset",
                key,
            },
            None,
        )
    };
    let patch = reset(&custom).unwrap();
    let mut result = custom.clone();
    result.replace_range(patch.bytes, &patch.new_text);
    assert_eq!(
        result,
        custom.replace(
            "t, v, vec4(0.2, /* G */ 0.3, 0.4, 0.5), v.x",
            "t, v, vec4(1.0, /* G */ 1.0, 1.0, 1.0), v.x"
        )
    );
    assert!(reset(&custom.replace("return tuaHitFlash", "return  tuaHitFlash")).is_err());
}

#[test]
fn noise_texture_override_checks_scope_and_type_before_resetting() {
    let item = templates()
        .iter()
        .find(|t| t.op.id == "sample:texture-noise-water")
        .unwrap();
    let src = format!("extern Image clouds;\n{}", item.source);
    let graph = shader_graph(&src, None).unwrap();
    let call = graph
        .nodes
        .iter()
        .find(|n| n.callee.is_some() && src[n.bytes.clone()].starts_with(&item.symbol))
        .unwrap();
    let change = |name| {
        let from = &graph
            .nodes
            .iter()
            .find(|n| n.uniform.as_ref().is_some_and(|u| u.name == name))
            .unwrap()
            .id;
        shader_graph_edit(
            &src,
            &call.id,
            GraphAction::PresetImage {
                key: item.op.id,
                port: "noisemap",
                from,
            },
            None,
        )
    };
    assert!(change("time").is_err());
    let patch = change("clouds").unwrap();
    let mut altered = src.clone();
    altered.replace_range(patch.bytes, &patch.new_text);
    assert_eq!(altered, src.replace(", noiseTexture,", ", clouds,"));
    let patch = shader_graph_edit(
        &altered,
        &call.id,
        GraphAction::Template {
            mode: "resetPreset",
            key: item.op.id,
        },
        None,
    )
    .unwrap();
    altered.replace_range(patch.bytes, &patch.new_text);
    assert_eq!(altered, src);
}
