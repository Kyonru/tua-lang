use super::*;
use crate::shader_graph::shader_graph;

const SHADER: &str = "extern number speed;\r\nfloat signalA(float v){return sin(v) * speed;}\r\nvec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)\r\n{\r\n    float x = uv.x;\r\n    float y = uv.y;\r\n    float a = signalA(x);\r\n    // retain this note\r\n    float b = cos(y);\r\n    return vec4(a, b, 0.0, 1.0);\r\n}\r\n";

fn run(
    source: &str,
    token: &str,
    kind: &str,
    name: &str,
    prepare: impl FnOnce(&Context, &mut SubgraphEdit),
) -> Result<String> {
    let g = shader_graph(source, None)?;
    let ctx = Context::new(source, &g)?;
    let id = g
        .nodes
        .iter()
        .rev()
        .find(|n| &source[n.bytes.clone()] == token)
        .map_or("", |n| n.id.as_str());
    let mut request = SubgraphEdit {
        kind: kind.into(),
        name: name.into(),
        ..Default::default()
    };
    prepare(&ctx, &mut request);
    let patch = edit(source, &g, id, &request)?;
    let mut changed = source.to_string();
    changed.replace_range(patch.bytes, &patch.new_text);
    Ok(changed)
}
fn extract(source: &str) -> Result<String> {
    run(source, "", "extract", "waves", |cx, e| {
        e.selection = cx
            .graph
            .nodes
            .iter()
            .filter(|n| matches!(&source[n.bytes.clone()], "signalA(x)" | "cos(y)"))
            .map(|n| n.id.clone())
            .collect();
    })
}
#[test]
fn extract_reuse_detach_reopen() {
    let first = extract(SHADER).unwrap();
    assert!(first.contains("float waves(float x, float y, out float tuaOut1)"));
    assert!(first.contains("float b;\r\n    float a = waves(x, y, b);"));
    assert_eq!(first.matches("// retain this note").count(), 1);
    let second = run(&first, "waves(x, y, b)", "instance", "waves", |cx, e| {
        e.target = cx
            .graph
            .nodes
            .iter()
            .find(|n| n.function.as_ref().is_some_and(|f| f.name == "effect"))
            .unwrap()
            .id
            .clone();
        e.arguments = vec!["y".into(), "x".into()];
    })
    .unwrap();
    assert!(second.contains("float tuaResult1 = waves(y, x, tuaOutput1);"));
    let shared = second.replace("cos(y)", "sin(y)");
    let detached = run(
        &shared,
        "waves(y, x, tuaOutput1)",
        "detach",
        "privateWaves",
        |_, _| {},
    )
    .unwrap();
    assert!(detached.contains("float tuaPrivate1(float v)"));
    assert!(detached.contains("float a = tuaPrivate1(x);"));
    assert_eq!(detached.matches("extern number speed;").count(), 1);
    assert!(detached.contains("float a = waves(x, y, b);"));
    assert!(detached.contains("privateWaves(y, x, tuaOutput1)"));
    let g = shader_graph(&detached, None).unwrap();
    assert_eq!(g.nodes.iter().filter(|n| n.results.len() == 2).count(), 2);
    assert!(g
        .nodes
        .iter()
        .any(|n| n.result_source.is_some_and(|(_, p)| p == 1)));
}

#[test]
fn reject_mutation_shadowing_gaps_and_control_flow() {
    for bad in [
        SHADER.replace("float b =", "x += 0.1; float b ="),
        SHADER.replace("return vec4", "a += 1.0; return vec4"),
        SHADER
            .replace("float a =", "if (x>0.0) return color; float a =")
            .replace("float b =", "if(y>0.0) return color; float b ="),
        SHADER.replace("return sin(v)", "v++; return sin(v)"),
        SHADER.replace("float a =", "float x = 3.0; float a ="),
    ] {
        assert!(extract(&bad).is_err(), "{bad}");
    }
}
#[test]
fn signature_rewrites_all_calls_or_none() {
    let src = "float gain(float x){return x * 0.5;} float f(){return gain(0.5) + gain(0.5);}";
    let changed = run(src, "gain(0.5)", "interface", "scaleValue", |_, e| {
        e.ports.push(Parameter {
            name: "amount".into(),
            ty: "float".into(),
            role: "control".into(),
            default: "0.75".into(),
        });
    })
    .unwrap();
    assert_eq!(changed.matches("scaleValue(0.5)").count(), 2);
    assert!(changed.contains("float /*tua:control=0.75*/ amount"));
    assert!(changed.contains("return amount * 0.5;"));
    let ambiguous = src.replace(
        "float f()",
        "float gain(float x,float y){return x+y;} float f()",
    );
    let change =
        |_: &Context, e: &mut SubgraphEdit| e.ports.push(Parameter::parse("float value").unwrap());
    assert!(run(&ambiguous, "gain(0.5)", "interface", "scaleValue", change).is_err());
    assert!(run(
        &src.replace("gain(0.5);", "gain(true);"),
        "gain(0.5)",
        "interface",
        "scaleValue",
        change
    )
    .is_err());
}
#[test]
fn creating_a_control_keeps_arguments_unless_replacement_is_explicit() {
    let src = "float pair(float x){return x+0.1;} float f(){return pair(0.2)+pair(0.8);}";
    let convert = |src: &str, replace: bool| {
        run(src, "pair(0.2)", "interface", "pair", |_, edit| {
            edit.ports
                .push(Parameter::parse("float /*tua:control=0.5*/ x").unwrap());
            if replace {
                edit.replace_inputs.insert(0);
            }
        })
    };
    assert!(convert(src, false).unwrap().contains("pair(0.2)+pair(0.8)"));
    assert!(convert(src, true).unwrap().contains("pair(0.5)+pair(0.5)"));
    let computed = src.replace("pair(0.8)", "pair(cos(0.8))");
    assert!(convert(&computed, false)
        .unwrap()
        .contains("pair(cos(0.8))"));
    assert!(convert(&computed, true).is_err());
    let existing = src.replace("float x", "float /*tua:control=0.2*/ x");
    assert!(convert(&existing, false)
        .unwrap()
        .contains("pair(0.5)+pair(0.8)"));
}

#[test]
fn changing_control_types_requires_consent_for_each_port() {
    let src = "bool same(float /*tua:control=0.2*/ x, float /*tua:control=0.2*/ y){return x == y;}
bool f(){return same(0.2, 0.2) && same(0.8, 0.2);}";
    let convert = |src: &str, replace: &[usize]| {
        run(src, "same(0.2, 0.2)", "interface", "same", |_, edit| {
            for name in ["x", "y"] {
                let declaration = format!("bool /*tua:control=false*/ {name}");
                edit.ports.push(Parameter::parse(&declaration).unwrap());
            }
            edit.replace_inputs.extend(replace);
        })
    };
    for replace in [&[][..], &[0], &[1]] {
        assert!(convert(src, replace)
            .unwrap_err()
            .contains("explicitly replacing"));
    }
    let changed = convert(src, &[0, 1]).unwrap();
    assert_eq!(changed.matches("same(false, false)").count(), 2);
    assert!(changed.contains("bool /*tua:control=false*/ x, bool /*tua:control=false*/ y"));
    let computed = src.replace("0.8", "cos(0.8)");
    assert!(convert(&computed, &[0, 1])
        .unwrap_err()
        .contains("computed"));
}

#[test]
fn custom_checks_signature_and_body_before_insertion() {
    let custom = |code: &str| {
        run(SHADER, "", "custom", "customWave", |_, e| {
            e.source = code.into()
        })
    };
    assert!(custom("float customWave(float v, out float a){a=cos(v);return sin(v);}").is_ok());
    for bad in [
        "float customWave(float gl_gain){return gl_gain;}",
        "float customWave(float x){float gl_local=x; return gl_local;}",
        "float customWave(float x){float bad__name=x; return bad__name;}",
        "float customWave(float x){return true;}",
        "float customWave(inout float x){return x;}",
        "float customWave(float x){return customWave(x);}",
        "float customWave(float x){return unknown(x);}",
        "float customWave(float x){if(x>0.0)return x;return 0.0;}",
        "float customWave(float x){return x;} float extra(){return 2.0;}",
    ] {
        assert!(custom(bad).is_err(), "{bad}");
    }
}

#[test]
fn result_wires_use_the_existing_local_without_repeating_the_call() {
    let src = extract(SHADER).unwrap();
    let graph = shader_graph(&src, None).unwrap();
    let call = graph.nodes.iter().find(|n| n.results.len() == 2).unwrap();
    let chain = serde_json::from_value(
        serde_json::json!({"root":{"from":call.id,"output":"result1"},"nodes":[]}),
    )
    .unwrap();
    let target = graph
        .nodes
        .iter()
        .find(|n| &src[n.bytes.clone()] == "0.0")
        .unwrap();
    let patch = super::super::chain::connect(&src, &graph, target, &chain).unwrap();
    assert_eq!(patch.new_text, "b");
    let earlier = graph
        .nodes
        .iter()
        .find(|n| &src[n.bytes.clone()] == "uv.x")
        .unwrap();
    assert!(super::super::chain::connect(&src, &graph, earlier, &chain).is_err());
}

#[test]
fn linked_arguments_cannot_smuggle_in_a_sibling_or_mutating_call() {
    let shader = "float gain(float v){return v;} float side(float v){v++;return v;} float mainGain(float x){return gain(x);}";
    let link = |arg: &str| {
        run(shader, "gain(x)", "instance", "gain", |cx, e| {
            e.arguments = vec![arg.into()];
            e.target = cx
                .graph
                .nodes
                .iter()
                .find(|n| n.function.as_ref().is_some_and(|f| f.name == "mainGain"))
                .unwrap()
                .id
                .clone();
        })
    };
    assert!(link("sin(x)").is_ok());
    assert!(link("side(x)").is_err());
    assert!(link("x) + side(x").is_err());
}

#[test]
fn extraction_tracks_nested_nodes_in_locals_and_identical_expression_slots() {
    let repeated = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) { return vec4(sin(0.5), sin(0.5), 0.0, 1.0); }";
    for (source, selected) in [
        (SHADER, ["signalA(x)", "cos(y)"]),
        (repeated, ["sin(0.5)", "sin(0.5)"]),
    ] {
        let graph = shader_graph(source, None).unwrap();
        let selection = graph
            .nodes
            .iter()
            .filter(|n| selected.contains(&&source[n.bytes.clone()]))
            .map(|n| n.id.clone())
            .rev()
            .collect();
        let request = SubgraphEdit {
            kind: "extract".into(),
            name: "waves".into(),
            selection,
            ..Default::default()
        };
        let patch = edit(source, &graph, "", &request).unwrap();
        let mut calls = vec![];
        for (id, kind, range) in &patch.extracted_ranges {
            let node = graph.nodes.iter().find(|n| &n.id == id).unwrap();
            assert_eq!(node.kind, *kind);
            assert_eq!(&patch.new_text[range.clone()], &source[node.bytes.clone()]);
            if node.kind == "function_call" {
                calls.push(range.clone());
            }
        }
        assert_eq!(calls.len(), 2);
        assert!(calls[0].end < calls[1].start);
        assert!(patch.extracted_ranges.len() > 2);
        assert!(calls[1].end < patch.new_text.find("return ").unwrap());
    }
}

#[test]
fn detach_maps_the_selected_call_and_renamed_dependencies_by_tree_position() {
    let source = concat!(
        "extern number clockTime;\r\n",
        "float leaf(float v) { return sin(v + clockTime); }\r\n",
        "float waves(float x) { /* 🌊 */ return leaf(x) + leaf(x); }\r\n",
        "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {\r\n",
        "    float x = uv.x; float a = waves(x); float b = waves(x);\r\n",
        "    return vec4(a, b, 0.0, 1.0);\r\n}",
    );
    let graph = shader_graph(source, None).unwrap();
    let selected = graph
        .nodes
        .iter()
        .rfind(|n| &source[n.bytes.clone()] == "waves(x)")
        .unwrap();
    let request = SubgraphEdit {
        kind: "detach".into(),
        name: "myLongPrivateWave".into(),
        ..Default::default()
    };
    let patch = edit(source, &graph, &selected.id, &request).unwrap();
    let mut updated = source.to_owned();
    updated.replace_range(patch.bytes, &patch.new_text);
    let next = shader_graph(&updated, None).unwrap();
    let mapped = |text: &str| {
        patch
            .mapped_nodes
            .iter()
            .filter_map(|&(from, to)| {
                let old = &graph.nodes[from];
                let new = &next.nodes[to];
                assert_eq!(old.kind, new.kind);
                (&source[old.bytes.clone()] == text).then(|| &updated[new.bytes.clone()])
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(mapped("waves(x)"), ["waves(x)", "myLongPrivateWave(x)"]);
    assert_eq!(mapped("leaf(x)"), ["tuaPrivate1(x)", "tuaPrivate1(x)"]);
    assert_eq!(mapped("sin(v + clockTime)"), ["sin(v + clockTime)"]);
    assert_eq!(mapped("/* 🌊 */"), ["/* 🌊 */"]);
    assert!(mapped("extern number clockTime;").is_empty());
    assert_eq!(updated.matches("extern number clockTime;").count(), 1);
}

#[test]
fn interface_maps_ports_body_and_repeated_calls_across_control_markers() {
    let source = "float gain(in float x, float /*tua:control=0.5*/ y, out float z) { z = cos(y); return sin(x); }\r\n\
        vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) { float a; float b;\r\n\
        float day = gain(0.5, 0.5, a); float night = gain(0.5, 0.5, b); return vec4(day, night, a, b); }";
    let graph = shader_graph(source, None).unwrap();
    let owner = &graph.nodes[0];
    let request = SubgraphEdit {
        kind: "interface".into(),
        name: "adjusted".into(),
        ports: [
            "float /*tua:control=0.75*/ amount",
            "float phase",
            "out float result",
        ]
        .map(|p| Parameter::parse(p).unwrap())
        .into(),
        replace_inputs: BTreeSet::from([0]),
        ..Default::default()
    };
    let patch = edit(source, &graph, &owner.id, &request).unwrap();
    let mut updated = source.to_owned();
    updated.replace_range(patch.bytes, &patch.new_text);
    let after = shader_graph(&updated, None).unwrap();
    let moved = |old: &str| {
        patch
            .mapped_nodes
            .iter()
            .filter_map(|&(from, to)| {
                let node = &graph.nodes[from];
                (&source[node.bytes.clone()] == old)
                    .then(|| &updated[after.nodes[to].bytes.clone()])
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(moved("in float x"), ["float /*tua:control=0.75*/ amount"]);
    assert_eq!(moved("float /*tua:control=0.5*/ y"), ["float phase"]);
    assert!(moved("/*tua:control=0.5*/").is_empty());
    assert_eq!(moved("out float z"), ["out float result"]);
    assert_eq!(moved("cos(y)"), ["cos(phase)"]);
    assert_eq!(moved("sin(x)"), ["sin(amount)"]);
    assert_eq!(moved("gain(0.5, 0.5, a)"), ["adjusted(0.75, 0.5, a)"]);
    assert_eq!(moved("gain(0.5, 0.5, b)"), ["adjusted(0.75, 0.5, b)"]);
    assert_eq!(moved("0.5"), ["0.75", "0.5", "0.75", "0.5"]);
}

#[test]
fn adding_an_identical_linked_instance_maps_only_the_previous_call() {
    let source = "float gain(float x){return x;} float f(){return gain(0.5);}";
    let graph = shader_graph(source, None).unwrap();
    let call = graph.nodes.iter().position(|n| n.callee.is_some()).unwrap();
    let request = SubgraphEdit {
        kind: "instance".into(),
        name: "gain".into(),
        target: graph
            .nodes
            .iter()
            .find(|n| n.function.as_ref().is_some_and(|f| f.name == "f"))
            .unwrap()
            .id
            .clone(),
        arguments: vec!["0.5".into()],
        ..Default::default()
    };
    let patch = edit(source, &graph, &graph.nodes[call].id, &request).unwrap();
    let mut updated = source.to_owned();
    updated.replace_range(patch.bytes, &patch.new_text);
    let after = shader_graph(&updated, None).unwrap();
    let calls: Vec<_> = after
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.callee.is_some())
        .map(|(i, _)| i)
        .collect();
    assert_eq!(calls.len(), 2);
    assert!(patch.mapped_nodes.contains(&(call, calls[1])));
    assert!(!patch.mapped_nodes.iter().any(|&(_, to)| to == calls[0]));
}
