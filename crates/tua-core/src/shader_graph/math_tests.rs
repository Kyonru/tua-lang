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
    rotations(out);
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

fn rotations(out: &mut String) {
    check(
        out,
        "quaternionInverse",
        "
        return tuaQuaternionInverse(vec4(0.0)) == vec4(0.0,0.0,0.0,1.0)
            && tuaQuaternionInverse(vec4(0.0,2.0,0.0,0.0)) == vec4(0.0,-0.5,0.0,0.0);",
    );
    check(
        out,
        "quaternionFromEuler",
        "
        vec4 q = tuaQuaternionFromEuler(vec3(90.0,90.0,0.0));
        return distance(q,vec4(0.5,0.5,-0.5,0.5)) < 0.0001;",
    );
    check(
        out,
        "quaternionFromAngleAxis",
        "
        vec4 q = tuaQuaternionFromAngleAxis(90.0,vec3(0.0));
        return distance(q,vec4(0.0,0.0,0.70710678,0.70710678)) < 0.0001;",
    );
    check(
        out,
        "quaternionToAngleAxis",
        "
        vec3 axis;
        float angle = tuaQuaternionToAngleAxis(vec4(0.0,-2.0,0.0,2.0),axis);
        return abs(angle-90.0) < 0.001 && distance(axis,vec3(0.0,-1.0,0.0)) < 0.0001;",
    );
    check(
        out,
        "quaternionFromToRotation",
        "
        vec3 v = vec3(1.0,2.0,3.0);
        vec4 q = tuaQuaternionFromToRotation(v,-v);
        vec4 same = tuaQuaternionFromToRotation(vec3(0.0),vec3(0.0));
        return abs(dot(q.xyz,v)) < 0.0001 && abs(length(q)-1.0) < 0.0001
            && q.w == 0.0 && same.w == 1.0;",
    );
    check(
        out,
        "quaternionMultiply",
        "
        vec4 q = tuaQuaternionMultiply(vec4(1.0,0.0,0.0,1.0),vec4(0.0,2.0,0.0,2.0));
        return distance(q,vec4(0.5)) < 0.0001;",
    );
    check(
        out,
        "quaternionRotateVector",
        "
        vec3 v = vec3(2.0,0.0,0.0);
        vec3 turned = tuaQuaternionRotateVector(v,vec4(0.0,0.0,3.0,3.0));
        return distance(turned,vec3(0.0,2.0,0.0)) < 0.0001
            && tuaQuaternionRotateVector(v,vec4(0.0)) == v;",
    );
    check(
        out,
        "quaternionSlerp",
        "
        vec4 startQ = vec4(0.0,0.0,0.0,1.0);
        vec4 endQ = vec4(0.0,0.0,-1.0,-1.0);
        vec4 mid = tuaQuaternionSlerp(startQ,endQ,0.5);
        return distance(mid,vec4(0.0,0.0,0.38268343,0.92387953)) < 0.0001
            && tuaQuaternionSlerp(startQ,-startQ,0.5) == startQ
            && tuaQuaternionSlerp(vec4(0.0),endQ,-1.0) == startQ;",
    );
}

#[test]
fn angle_and_axis_reconnect_from_one_quaternion_conversion() {
    let chain = json!({"root":{"from":"draft-compose","output":"out"},"nodes":[
        {"id":"draft-compose","operation":"quaternionFromAngleAxis","links":{
            "angledeg":{"from":"draft-split","output":"angledeg"},
            "axis":{"from":"draft-split","output":"axis"}}},
        {"id":"draft-split","operation":"quaternionToAngleAxis"}
    ]});
    let src = apply(PIXEL, "c", chain).unwrap();
    assert_eq!(src.matches("tuaQuaternionToAngleAxis(").count(), 2);
    assert!(src.contains("tuaQuaternionFromAngleAxis(tuaWire2, tuaWire1)"));
    let graph = shader_graph(&src, None).unwrap();
    let call = graph.nodes.iter().find(|n| n.results.len() == 2).unwrap();
    assert_eq!(
        (call.results[0].ty.as_str(), call.results[1].ty.as_str()),
        ("float", "vec3")
    );
}
