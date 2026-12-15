use super::*;
use std::fmt::Write;

// Compare in floating point before RGBA8 clamping can hide a sign error,
// a non-finite result or a wrong integer. Exercise both LÖVE entry points
// for stage-independent math, using the actual catalog definitions.
fn check(out: &mut String, id: &str, test: &str) {
    let op = operations().iter().find(|op| op.id == id).unwrap();
    let port = &op.outputs[0];
    let (source, target) = fixture(port.ty, "pixel");
    let patch = apply(&source, target, single(id, &port.id)).unwrap();
    let (definitions, _) = patch.split_once("vec4 effect").unwrap();
    let body = format!("{definitions}bool checkValue() {{\n{test}\n}}\n");
    let color = "checkValue() ? vec4(1.0) : vec4(0.0)";
    writeln!(out, "  {{'{id} pixel', 1, [[{body}vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {{ return {color}; }}]]}},").unwrap();
    if op.stage == "any" {
        writeln!(
            out,
            "  {{'{id} vertex', 1, [[{body}varying vec4 result;
#ifdef VERTEX
vec4 position(mat4 m, vec4 p) {{ result = {color}; return m*p; }}
#endif
#ifdef PIXEL
vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {{ return result; }}
#endif
]]}},"
        )
        .unwrap();
    }
}

pub(super) fn fixtures(out: &mut String) {
    check(
        out,
        "complexConjugate",
        "return tuaComplexConjugate(vec2(-2.0,3.0)) == vec2(-2.0,-3.0);",
    );
    check(
        out,
        "complexReciprocal",
        "
        return distance(tuaComplexReciprocal(vec2(3.0,4.0)),vec2(0.12,-0.16)) < 0.0001
            && tuaComplexReciprocal(vec2(0.0)) == vec2(0.0);",
    );
    check(
        out,
        "complexMultiply",
        "return tuaComplexMultiply(vec2(2.0,3.0),vec2(-1.0,2.0)) == vec2(-8.0,1.0);",
    );
    check(
        out,
        "complexDivide",
        "
        vec2 a = vec2(2.0,3.0);
        return distance(tuaComplexDivide(a,vec2(-1.0,2.0)),vec2(0.8,-1.4)) < 0.0001
            && tuaComplexDivide(a,vec2(0.0)) == vec2(0.0);",
    );
    check(
        out,
        "complexExp",
        "return distance(tuaComplexExp(vec2(0.0,3.14159265)),vec2(-1.0,0.0)) < 0.0001;",
    );
    check(
        out,
        "complexLog",
        "
        return distance(tuaComplexLog(vec2(0.0)),vec2(-6.907755,0.0)) < 0.0001
            && distance(tuaComplexLog(vec2(0.0,-1.0)),vec2(0.0,-1.57079633)) < 0.0001;",
    );
    check(out, "complexPower", "
        return tuaComplexPower(vec2(0.0),vec2(0.0)) == vec2(1.0,0.0)
            && tuaComplexPower(vec2(0.0),vec2(-1.0,0.0)) == vec2(0.0)
            && distance(tuaComplexPower(vec2(0.0,1.0),vec2(0.0,1.0)),vec2(0.20787958,0.0)) < 0.0001;");
}

#[test]
fn complex_wire_preserves_the_operand_and_recognizes_its_helper() {
    let src = insert(PIXEL, "uv", "complexPower").unwrap();
    assert!(src.contains("/* keep */ tuaComplexPower(uv, vec2(2.0, 0.0))"));
    let graph = shader_graph(&src, None).unwrap();
    assert!(graph.nodes.iter().any(|n| n.socket.is_some_and(|s| s.input)
        && n.callee
            .and_then(|i| graph.nodes[i].function.as_ref())
            .is_some_and(|f| f.operation == Some("complexPower"))));
    let edited = src.replace("80.0", "70.0");
    let graph = shader_graph(&edited, None).unwrap();
    assert!(!graph
        .nodes
        .iter()
        .any(|n| n.function.as_ref().is_some_and(|f| f.operation.is_some())));
}
