use super::*;
use std::fmt::Write;

#[test]
fn editing_a_recipe_keeps_the_original_and_reuses_only_exact_definitions() {
    let src = format!("#pragma language glsl3\r\n// tint\r\n{PIXEL}");
    let first = insert(&src, "c", "invertColor").unwrap();
    assert!(first.starts_with("#pragma language glsl3\r\n// tint\r\nvec4 tuaInvertColor"));
    assert!(!first.replace("\r\n", "").contains('\n'));
    let again = insert(&first, "c", "invertColor").unwrap();
    assert_eq!(again.matches("vec4 tuaInvertColor(").count(), 1);
    assert!(again.contains("tuaInvertColor(tuaInvertColor(c, 1.0), 1.0)"));
    let wrap = insert(&first, "tuaInvertColor(c, 1.0)", "brightness").unwrap();
    assert!(wrap.contains("tuaBrightness(tuaInvertColor(c, 1.0), 1.0)"));
    let changed = first.replace("1.0 - color.rgb", "0.8 - color.rgb");
    let next = insert(&changed, "c", "invertColor").unwrap();
    assert!(next.contains("0.8 - color.rgb"));
    assert!(next.contains("tuaInvertColor(tuaInvertColor2(c, 1.0), 1.0)"));
    let shadow = PIXEL
        .replace("vec4 c", "vec4 tuaInvertColor")
        .replace("* c;", "* tuaInvertColor;");
    assert!(insert(&shadow, "tuaInvertColor", "invertColor")
        .unwrap()
        .contains("tuaInvertColor2(tuaInvertColor,"));
    assert!(insert(
        &format!("float mix(float v) {{return v;}}\n{PIXEL}"),
        "c",
        "invertColor"
    )
    .is_err());
}

fn sample(id: &str, output: &str, params: Value, colors: &[(&str, [f64; 4])]) -> String {
    let mut req = single(id, output);
    req["nodes"][0]["values"] = params;
    for (port, [r, g, b, a]) in colors {
        let from = format!("draft-color-{port}");
        req["nodes"][0]["links"][port] = json!({"from":from, "output":"out"});
        req["nodes"].as_array_mut().unwrap().push(json!({
            "id":from, "operation":"vec4Constant",
            "values":{"r":format!("{r:?}"),"g":format!("{g:?}"),"b":format!("{b:?}"),"a":format!("{a:?}")}
        }));
    }
    let op = operations().iter().find(|op| op.id == id).unwrap();
    let ty = op.outputs.iter().find(|p| p.id == output).unwrap().ty;
    let (src, target) = fixture(ty, "pixel");
    let shader = apply(&src, target, req).unwrap();
    let graph = shader_graph(&shader, None).unwrap();
    assert!(
        graph.nodes.iter().any(|n| n.socket.is_some()
            && n.callee
                .and_then(|d| graph.nodes[d].function.as_ref())
                .is_some_and(|f| f.operation == Some(id))),
        "{shader}"
    );
    shader
}

const A: [f64; 4] = [0.2, 0.6, 0.8, 0.4];
const B: [f64; 4] = [0.9, 0.5, 0.3, 0.75];

pub(super) fn fixtures(out: &mut String) {
    // Linear RGB under D65. Normalize signed channels for RGBA8 readback.
    for (space, expected) in [
        ("1.0", [0.77838, 0.32723, 0.28678, 0.4]),
        ("2.0", [0.77838, 0.77443, 0.47748, 0.4]),
    ] {
        let shader = sample(
            "labColorConvert",
            "out",
            json!({"to":space}),
            &[("color", A)],
        );
        let (body, call) = shader.rsplit_once("return ").unwrap();
        let call = call.split_once(';').unwrap().0;
        let probe = format!(
            "{body}vec4 v = {call}; return vec4(v.rgb * 0.01 + vec3(0.0, 0.5, 0.5), v.a);}}"
        );
        rgba(out, space, &probe, expected);
    }
    let opposite = [0.84664, 0.45589, 0.32254, 0.4];
    rgba(
        out,
        "complement",
        &sample("labComplementary", "out", json!({}), &[("color", A)]),
        opposite,
    );
    for (id, port, expected) in [
        ("labSplitScheme", "plus", [0.39287, 0.53323, 0.89331, 0.4]),
        ("labSplitScheme", "minus", [0.20557, 0.62287, 0.55697, 0.4]),
        ("labDualScheme", "plus", [0.39287, 0.53323, 0.89331, 0.4]),
        ("labDualScheme", "opposite", opposite),
        (
            "labDualScheme",
            "oppositeplus",
            [0.61729, 0.52945, 0.26948, 0.4],
        ),
    ] {
        rgba(
            out,
            port,
            &sample(id, port, json!({"angle":"45.0"}), &[("color", A)]),
            expected,
        );
    }

    for (id, values, expected) in [
        (
            "desaturate",
            json!({"amount":"1.0"}),
            [0.5032, 0.5032, 0.5032, 0.4],
        ),
        (
            "hueShift",
            json!({"shift":"0.33333333"}),
            [0.8, 0.2, 0.6, 0.4],
        ),
        (
            "invertColor",
            json!({"amount":"0.75"}),
            [0.65, 0.45, 0.35, 0.4],
        ),
        ("contrast", json!({"amount":"0.5"}), [0.35, 0.55, 0.65, 0.4]),
        (
            "posterizeColor",
            json!({"steps":"4.0"}),
            [0.0, 0.5, 0.75, 0.4],
        ),
        ("brightness", json!({"amount":"1.5"}), [0.3, 0.9, 1.0, 0.4]),
        (
            "gammaCorrect",
            json!({"gamma":"2.0"}),
            [0.44721, 0.7746, 0.89443, 0.4],
        ),
    ] {
        rgba(
            out,
            id,
            &sample(id, "out", values, &[("color", A)]),
            expected,
        );
    }
    for (id, expected) in [
        ("multiplyColor", [0.18, 0.3, 0.24, 0.3]),
        ("blendAdd", [1.0, 1.0, 1.0, 1.0]),
        ("blendScreen", [0.92, 0.8, 0.86, 0.75]),
        ("blendOverlay", [0.36, 0.6, 0.72, 0.75]),
    ] {
        rgba(
            out,
            id,
            &sample(id, "out", json!({}), &[("a", A), ("b", B)]),
            expected,
        );
    }
}

fn rgba(out: &mut String, id: &str, shader: &str, [r, g, b, a]: [f64; 4]) {
    writeln!(out, "  {{'{id}', {{{r},{g},{b},{a}}}, [[{shader}]]}},").unwrap();
}

#[test]
fn color_connections_reopen_as_typed_calls() {
    fixtures(&mut String::new());
}

#[test]
fn schemes_bind_each_output_once_and_do_not_trust_a_modified_conversion() {
    let src = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {return c;}";
    let chain = json!({"root":{"from":"draft-final","output":"out"},"nodes":[
        {"id":"draft-final","operation":"blendScreen","links":{
            "a":{"from":"draft-scheme","output":"plus"},
            "b":{"from":"draft-scheme","output":"minus"}}},
        {"id":"draft-scheme","operation":"labSplitScheme","links":{"color":{"from":"draft-tex","output":"out"}}},
        {"id":"draft-tex","operation":"textureColor"}
    ]});
    let shader = apply(src, "c", chain).unwrap();
    assert_eq!(shader.matches("Texel(").count(), 1);
    assert_eq!(shader.matches("tuaLabSplitScheme(").count(), 2);
    assert!(shader.contains("tuaBlendScreen(tuaWire2, tuaWire1)"));
    let graph = shader_graph(&shader, None).unwrap();
    let call = graph.nodes.iter().find(|n| n.results.len() == 2).unwrap();
    assert_eq!(call.results[1].label, "-Angle");
    let changed = shader.replace("116.0", "115.0");
    let other = changed.replace(
        "return tuaBlendScreen",
        "vec4 extra = c; return tuaBlendScreen",
    );
    let next = insert(&other, "c", "labComplementary").unwrap();
    assert!(next.contains("tuaLabColorConvert2(color, 0.0, 1.0)"));
    assert!(next.contains("115.0"));
}
