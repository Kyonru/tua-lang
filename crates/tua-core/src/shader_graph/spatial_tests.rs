use super::*;
use std::fmt::Write;

// Feed off-center coordinates through the actual graph edit. The generated
// effect signature uses noncanonical names to exercise positional binding.
fn probe(out: &mut String, id: &str, result: &str, values: Value, uv: &str, expected: &[f64]) {
    let operation = operations().iter().find(|op| op.id == id).unwrap();
    let port = operation.outputs.iter().find(|p| p.id == result).unwrap();
    let (source, target) = fixture(port.ty, "pixel");
    let source = source
        .replace("Image t, vec2 uv", "Image sheet, vec2 coord")
        .replace("{return", &format!("{{coord = {uv}; return"));
    let mut chain = single(id, result);
    chain["nodes"][0]["values"] = values;
    let shader = apply(&source, target, chain).unwrap_or_else(|e| panic!("{id}: {e}"));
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
        ("polarCoordinates", "out", json!({}), [0.707107, 0.875]),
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
