use super::{lock, uncommented, verify};
use crate::shader_graph::{
    edit_graph, plan_edit, resolve, shader_graph_edit, Chain, GraphAction, ShaderGraph,
};

/// The graph as M15 unlocks it, so the rules are tested before the canvas
/// depends on them.
fn unlocked(source: &str) -> ShaderGraph {
    let mut graph = resolve(source, None, true).unwrap();
    graph.lock = None;
    graph
}

fn id<'a>(source: &str, graph: &'a ShaderGraph, text: &str) -> &'a str {
    let found = |n: &&crate::shader_graph::GraphNode| {
        &source[n.bytes.clone()] == text && (n.socket.is_some() || n.uniform.is_some())
    };
    &graph
        .nodes
        .iter()
        .rfind(found)
        .unwrap_or_else(|| panic!("no value {text}"))
        .id
}

fn act(source: &str, text: &str, action: GraphAction<'_>) -> Result<String, String> {
    let graph = unlocked(source);
    let patch = plan_edit(source, &graph, id(source, &graph, text), action, None)
        .unwrap_or_else(|reason| panic!("the planner stopped {text}: {reason}"));
    verify(source, &patch)?;
    let mut edited = source.to_owned();
    edited.replace_range(patch.bytes, &patch.new_text);
    Ok(edited)
}

fn connect(source: &str, from: &str, to: &str) -> Result<String, String> {
    let graph = unlocked(source);
    let chain: Chain = serde_json::from_value(serde_json::json!({
        "root": {"from": id(source, &graph, from), "output": "out"}, "nodes": []
    }))
    .unwrap();
    act(source, to, GraphAction::Chain(&chain))
}

/// A hand-written edit, for rules that the planner also guards.
fn check(source: &str, from: &str, to: &str) -> Result<String, String> {
    let at = source.rfind(from).unwrap();
    let patch = super::super::wires::checked_patch(source, at..at + from.len(), to.into())?;
    verify(source, &patch).map(|()| to.into())
}

/// Directives before an effect with these statements.
fn shader(directives: &str, body: &str) -> String {
    format!(
        "{directives}\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{{\n{body}\n}}\n"
    )
}

fn refuses(result: Result<String, String>, parts: &[&str]) {
    let reason = result.expect_err("the edit should be refused");
    for part in parts {
        assert!(reason.contains(part), "{reason}");
    }
}

#[test]
fn comments_never_lock_a_shader() {
    let source = "/*\n # thanks to #shaders\n#define PI 3\n*/\n// #ifdef OLD\nfloat f(float x)\n{\n    return x * 0.5; // see #12\n}\n";
    assert_eq!(uncommented(source).len(), source.len());
    let graph = edit_graph(source, None).unwrap();
    assert!(graph.lock.is_none());
    let half = graph.nodes.iter().find(|n| n.numeric).unwrap();
    let patch = shader_graph_edit(source, &half.id, GraphAction::InsertWire("sin"), None).unwrap();
    assert_eq!(patch.new_text, "sin(0.5)");
    // A division is not a comment, and a comment can hide accents.
    assert_eq!(uncommented("a / b; // café\nc"), "a / b;         \nc");
    assert!(lock("// trailing \\\n#define A 1\n").is_some());
}

#[test]
fn the_lock_names_the_first_directive_in_the_way() {
    let named = |source: &str| {
        let lock = lock(source).unwrap();
        (lock.line, lock.directive)
    };
    assert!(lock("#pragma language glsl3\n").is_none());
    assert_eq!(
        named("#pragma language glsl3\n/* a\n b */\n  #define PI 3.14 // pi\n"),
        (4, "#define PI 3.14 // pi".into())
    );
    // A stage block is blamed only when it is the only obstacle.
    let staged = "#ifdef VERTEX\nextern float a;\n#endif\n";
    assert_eq!(named(staged), (1, "#ifdef VERTEX".into()));
    assert_eq!(
        named(&format!("{staged}#ifdef GLOW\n#endif\n")),
        (4, "#ifdef GLOW".into())
    );
    assert_eq!(named("float a; # b\n").0, 1);
}

#[test]
fn a_local_that_a_macro_reads_keeps_its_declaration() {
    let body = "    float base = uv.x * 0.5;\n    return vec4(GLOW, uv.y, 0.25, 1.0);";
    for directives in [
        "#define GLOW (base * 2.0)",
        "#define GLOW (INNER + 1.0)\n#define INNER base",
    ] {
        let source = shader(directives, body);
        refuses(
            act(&source, "uv.x * 0.5", GraphAction::RenameResult("other")),
            &["base", " on line "],
        );
        let graph = unlocked(&source);
        let local = graph
            .nodes
            .iter()
            .find(|n| n.kind == "local_declaration")
            .unwrap();
        let ids = [local.id.clone()];
        let patch = plan_edit(&source, &graph, &ids[0], GraphAction::Remove(&ids), None).unwrap();
        refuses(verify(&source, &patch).map(|()| String::new()), &["base"]);
    }
    // Changing its value is the edit the author asked for.
    let source = shader("#define GLOW (base * 2.0)", body);
    assert!(act(&source, "uv.x", GraphAction::InsertWire("sin"))
        .unwrap()
        .contains("float base = sin(uv.x) * 0.5;"));
    // So is renaming it when nothing uses the macro.
    let unused = source.replace("vec4(GLOW", "vec4(base");
    assert!(act(&unused, "uv.x * 0.5", GraphAction::RenameResult("other")).is_ok());
}

#[test]
fn a_macro_that_replaces_a_built_in_is_not_inserted() {
    for directives in [
        "#define sin(x) ((x) * 0.1)",
        "#define sin 3.0 +",
        "#define sin 0.5",
    ] {
        let source = shader(directives, "    return vec4(uv.x, uv.y, 0.25, 1.0);");
        refuses(
            act(&source, "uv.x", GraphAction::InsertWire("sin")),
            &["#define sin on line 1"],
        );
        assert!(act(&source, "uv.x", GraphAction::InsertWire("cos")).is_ok());
    }
}

#[test]
fn a_new_name_cannot_be_a_macro() {
    let source = shader(
        "#define part 3.0",
        "    float wave = uv.x * 0.5;\n    return vec4(wave, uv.y, 0.25, part);",
    );
    let renamed = check(&source, "float wave", "float part");
    refuses(renamed, &["#define part on line 1"]);
}

#[test]
fn stage_declarations_stay_in_their_stage() {
    let source = "#ifdef VERTEX\nextern float sway;\nvec4 position(mat4 transform, vec4 pos)\n{\n    return transform * pos * sway;\n}\n#endif\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(uv.x, uv.y, 0.25, 1.0);\n}\n#endif\n";
    refuses(
        connect(source, "extern float sway;", "0.25"),
        &["sway", "#ifdef VERTEX on line 1"],
    );
    let shared = source.replacen(
        "#ifdef VERTEX\nextern float sway;\n",
        "extern float sway;\n#ifdef VERTEX\n",
        1,
    );
    assert!(connect(&shared, "extern float sway;", "0.25")
        .unwrap()
        .contains("vec4(uv.x, uv.y, sway, 1.0)"));
}

#[test]
fn conditional_declarations_do_not_leave_their_block() {
    let body = "    return vec4(uv.x, uv.y, 0.25, 1.0);";
    let source = shader("#ifdef GLOW\nextern float glow;\n#endif", body);
    let reason = check(&source, "0.25", "glow").unwrap_err();
    assert!(reason.contains("#ifdef GLOW on line 1"), "{reason}");
    // Neither branch's version exists in every configuration.
    let twice = "#ifdef GLOW\nfloat bend(float x) { return x; }\n#else\nfloat bend(float x) { return x * 2.0; }\n#endif";
    assert!(check(&shader(twice, body), "0.25", "bend(0.25)").is_err());
    // An existing use inside the block is untouched by an edit outside it.
    let inside = "    float a = uv.x;\n#ifdef GLOW\n    float b = a;\n    a = b * 2.0;\n#endif\n    return vec4(a, uv.y, 0.25, 1.0);";
    assert!(check(&shader("", inside), "0.25", "sin(0.25)").is_ok());
    assert!(check(&shader("", inside), "0.25", "b").is_err());
    // A local of the same name elsewhere is not this one.
    let other =
        "#ifdef GLOW\nextern float glow;\n#endif\nfloat half(float glow) { return glow * 0.5; }";
    assert!(check(&shader(other, body), "0.25", "glow").is_err());
}

#[test]
fn a_redefined_macro_keeps_each_value_in_place() {
    let body = "    float a = uv.x * GAIN;\n#undef GAIN\n#define GAIN 0.5\n    return vec4(a, uv.y * GAIN, 0.25, 1.0);";
    let source = shader("#define GAIN 2.0", body);
    refuses(connect(&source, "GAIN", "0.25"), &["GAIN on line 1"]);
    // Other values still connect around it.
    assert!(act(&source, "uv.y", GraphAction::InsertWire("sin")).is_ok());

    // One definition is the same value wherever it applies.
    let source = shader(
        "#define GAIN 2.0",
        "    return vec4(uv.x * GAIN, uv.y, 0.25, 1.0);",
    );
    assert!(connect(&source, "GAIN", "0.25")
        .unwrap()
        .contains("uv.y, GAIN, 1.0"));
    let body = "#ifdef GLOW\n#define GAIN 2.0\n    float b = GAIN;\n#endif\n    return vec4(uv.x, uv.y, 0.25, 1.0);";
    let source = shader("", body);
    refuses(check(&source, "0.25", "GAIN"), &["does not always apply"]);
}

#[test]
fn statement_macros_stop_every_edit() {
    let body = "    float a = uv.x;\n    STEP;\n    return vec4(a, uv.y, 0.25, 1.0);";
    for directives in ["#define STEP a += 0.5", "#define STEP \\\n    a = a * 2.0"] {
        let source = shader(directives, body);
        refuses(
            act(&source, "0.25", GraphAction::InsertWire("sin")),
            &["#define STEP on line 1"],
        );
    }
}

#[test]
fn an_edit_never_touches_a_directive() {
    let source = shader(
        "#define GAIN 2.0",
        "    return vec4(uv.x * GAIN, uv.y, 0.25, 1.0);",
    );
    let mut patch = super::super::wires::checked_patch(&source, 0..0, String::new()).unwrap();
    for (from, to) in [
        ("2.0", "3.0"),
        ("#define GAIN 2.0\n", ""),
        ("vec4 effect", "#define B 1\nvec4 effect"),
    ] {
        let at = source.find(from).unwrap();
        (patch.bytes, patch.new_text) = (at..at + from.len(), to.into());
        assert!(verify(&source, &patch)
            .unwrap_err()
            .contains("change a directive"));
    }
    // Adding a stage block is the one exception.
    let stage = "#ifdef VERTEX\nfloat unused;\n#endif\n";
    (patch.bytes, patch.new_text) = (0..0, stage.into());
    assert!(verify(&source, &patch).is_ok());
    // Comments and the space around a directive are not part of it.
    let noted = source.replace("2.0\n", "2.0 // strong\n");
    let at = noted.find(" // strong").unwrap();
    (patch.bytes, patch.new_text) = (at..at + 10, String::new());
    assert!(verify(&noted, &patch).is_ok());
}

#[test]
fn locked_shaders_still_refuse_every_connection() {
    let source = shader(
        "#define PI 3.14159",
        "    return vec4(uv.x * PI, uv.y, 0.25, 1.0);",
    );
    let graph = edit_graph(&source, None).unwrap();
    assert_eq!(graph.lock.as_ref().unwrap().line, 1);
    assert!(graph.nodes.iter().all(|n| n.socket.is_none()));
    let number = graph
        .nodes
        .iter()
        .rfind(|n| &source[n.bytes.clone()] == "0.25")
        .unwrap();
    assert!(shader_graph_edit(&source, &number.id, GraphAction::InsertWire("sin"), None).is_err());
    assert!(shader_graph_edit(&source, &number.id, GraphAction::Replace("0.5"), None).is_ok());
}
