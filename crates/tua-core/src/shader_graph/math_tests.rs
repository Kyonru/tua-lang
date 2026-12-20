use super::*;
use std::fmt::Write;

// Compare in floating point before RGBA8 clamping can hide a sign error,
// a non-finite result or a wrong integer. Exercise both LÖVE entry points
// for stage-independent math, using the actual catalog definitions.
pub(super) fn check(out: &mut String, id: &str, test: &str) {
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
    symmetry(out);
    random(out);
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

fn symmetry(out: &mut String) {
    check(
        out,
        "reflectionSymmetry",
        "
        vec2 center = vec2(0.5);
        vec2 line = vec2(0.0,2.0);
        vec2 left = tuaReflectionSymmetry(vec2(0.25,0.6),center,line,0.1);
        vec2 seam = tuaReflectionSymmetry(center,center,vec2(0.0),0.1);
        vec2 right = tuaReflectionSymmetry(vec2(0.75,0.5),center,line,0.1);
        return distance(left,right) < 0.0001 && seam == center && right.x == 0.75;",
    );
    check(
        out,
        "rotationSymmetry",
        "
        vec2 p = vec2(0.5);
        vec2 a = tuaRotationSymmetry(vec2(0.75,0.5),p,0.0,4.0);
        vec2 b = tuaRotationSymmetry(vec2(0.5,0.25),p,0.0,4.0);
        return distance(a,b) < 0.0001 && tuaRotationSymmetry(p,p,1.0,0.0) == p;",
    );
    check(
        out,
        "tilingSymmetry",
        "
        vec2 indexUV;
        vec2 pos;
        vec2 uv = tuaTilingSymmetry(vec2(-0.1251,0.0),0.25,0.0,0.0,indexUV,pos);
        if (indexUV.x != -1.0 || pos.x != -0.25 || abs(uv.x-0.6249)>0.0001) return false;
        uv = tuaTilingSymmetry(vec2(-0.125,0.0),0.25,0.0,0.0,indexUV,pos);
        if (indexUV.x != 0.0 || uv.x != 0.375) return false;
        uv = tuaTilingSymmetry(vec2(0.1,0.25),0.25,0.1,0.0,indexUV,pos);
        if (distance(uv,vec2(0.5))>0.0001 || indexUV.y != 1.0) return false;
        uv = tuaTilingSymmetry(vec2(0.5,0.8660254),1.0,0.0,1.0,indexUV,pos);
        if (indexUV != vec2(0.0,1.0) || distance(uv,vec2(0.5))>0.0001) return false;
        uv = tuaTilingSymmetry(vec2(1.0,0.5773503),1.0,0.0,2.0,indexUV,pos);
        if (indexUV != vec2(1.0,0.0) || distance(uv,vec2(0.5))>0.0001) return false;
        uv = tuaTilingSymmetry(vec2(0.5,0.5),1.0,0.0,3.0,indexUV,pos);
        return indexUV == vec2(1.0,0.0) && pos == vec2(0.5) && uv == vec2(0.5);",
    );
}

#[test]
fn tile_coordinates_and_index_are_separate_results() {
    let chain = json!({"root":{"from":"draft-add","output":"out"},"nodes":[
        {"id":"draft-add","operation":"addVec2","links":{
            "a":{"from":"draft-tiles","output":"tileuv"},
            "b":{"from":"draft-tiles","output":"cellindex"}}},
        {"id":"draft-tiles","operation":"tilingSymmetry","values":{"mode":"2.0"}}
    ]});
    let src = apply(PIXEL, "uv", chain).unwrap();
    assert_eq!(src.matches("tuaTilingSymmetry(").count(), 2);
    assert!(src.contains("tuaTilingSymmetry(uv, 0.25, 0.0, 2.0, tuaWire1, tuaWire2)"));
    assert!(src.contains("(tuaWire3 + tuaWire1)"));
}

fn random(out: &mut String) {
    check(
        out,
        "randomIntegerRange",
        "
        vec2 seed = vec2(-4.0, 13.0);
        float n = tuaRandomIntegerRange(seed,-2.9,3.0);
        return floor(n) == n && n >= -2.0 && n < 3.0
            && n == tuaRandomIntegerRange(seed,-2.9,3.0)
            && tuaRandomIntegerRange(seed,4.1,1.0) == 5.0;",
    );
    check(
        out,
        "randomCircle",
        "
        vec2 seed = vec2(4.0, 12.0);
        vec2 p = tuaRandomCircle(seed,0.0);
        vec2 edge = tuaRandomCircle(seed,1.0);
        return p == tuaRandomCircle(seed,0.0) && length(p) <= 1.0
            && abs(length(edge)-1.0) < 0.0001 && p != tuaRandomCircle(seed + 1.0,0.0);",
    );
    check(
        out,
        "randomSphere",
        "
        vec2 seed = vec2(-3.5, 8.0);
        vec3 p = tuaRandomSphere(seed,0.0);
        return p == tuaRandomSphere(seed,0.0) && length(p) <= 1.0
            && abs(length(tuaRandomSphere(seed,1.0))-1.0) < 0.0001
            && tuaRandomSphere(vec2(0.0),1.0).z == -1.0;",
    );
    check(
        out,
        "randomRotation",
        "
        vec2 seed = vec2(5.0,-3.0);
        vec4 q = tuaRandomRotation(seed);
        return abs(length(q)-1.0) < 0.0001 && q == tuaRandomRotation(seed)
            && q != tuaRandomRotation(seed.yx);",
    );
    check(
        out,
        "randomColor",
        "
        vec3 hsv;
        vec3 again;
        vec3 lo = vec3(0.9,0.6,0.7);
        vec3 hi = vec3(0.1,1.0,1.0);
        vec3 rgb = tuaRandomColor(vec2(2.0,5.0),lo,hi,hsv);
        vec3 other = tuaRandomColor(vec2(2.0,5.0),lo,hi,again);
        if (rgb != other || hsv != again || (hsv.x > 0.101 && hsv.x < 0.899)) return false;
        if (abs(rgb.r - hsv.z) > 0.0001 || hsv.y < 0.6 || hsv.z < 0.7) return false;
        vec3 green = vec3(1.0/3.0,1.0,1.0);
        return distance(tuaRandomColor(vec2(0.0),green,green,hsv),vec3(0.0,1.0,0.0)) < 0.0001;",
    );
}

#[test]
fn cell_index_drives_random_color_without_duplicating_the_tile_call() {
    let chain = json!({"root":{"from":"draft-color","output":"hsv"},"nodes":[
        {"id":"draft-color","operation":"randomColor","links":{"seed":{"from":"draft-tile","output":"cellindex"}}},
        {"id":"draft-tile","operation":"tilingSymmetry"}
    ]});
    let (source, target) = fixture("vec3", "pixel");
    let src = apply(&source, target, chain).unwrap();
    assert_eq!(src.matches("tuaTilingSymmetry(").count(), 2);
    assert!(src.contains("tuaRandomColor(tuaWire1, vec3(0.0, 0.55, 0.75), vec3(1.0), tuaWire4)"));
    assert!(src.contains("return vec4(tuaWire4, 1.0)"));
}

#[test]
fn tuple_edits_validate_arity_literals_and_stage_bindings_before_emission() {
    let mut power = single("complexPower", "out");
    power["nodes"][0]["values"] = json!({"b":"-1.0 0.5"});
    let src = apply(PIXEL, "uv", power.clone()).unwrap();
    assert!(src.contains("tuaComplexPower(vec2(0.5), vec2(-1.0, 0.5))"));
    for forged in [
        "1.0",
        "1.0 2.0 3.0",
        "1.0 0.5);discard;(",
        "1.0 1e999",
        "NaN 1.0",
    ] {
        power["nodes"][0]["values"]["b"] = json!(forged);
        assert!(apply(PIXEL, "uv", power.clone()).is_err());
    }
    let mut rotation = single("rotateUV", "out");
    rotation["nodes"][0]["values"] = json!({"uv":"1.0 0.0"});
    assert!(apply(PIXEL, "uv", rotation).is_err());
}

#[test]
fn color_tiles_example_recovers_seed_wire_and_editable_angle() {
    let source = include_str!("../../../../examples/features/src/assets/color-tiles.glsl");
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
            "tilingSymmetry",
            "randomColor",
            "complexMultiply",
            "quaternionFromAngleAxis",
            "quaternionRotateVector"
        ]
    );
    assert!(graph
        .nodes
        .iter()
        .any(|n| n.result_source == Some((calls[0].1, 1)) && &source[n.bytes.clone()] == "cell"));
    assert_eq!(
        apply(source, "15.0", single("float", "out")).unwrap(),
        with_constant(source, "vec4 rotation", "15.0", "0.0")
    );
}
