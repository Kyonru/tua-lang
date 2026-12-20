use super::{lock, uncommented, verify, Macros};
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
        &source[n.bytes.clone()] == text
            && (n.socket.is_some() || n.uniform.is_some() || n.macro_type.is_some())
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
    assert!(lock(
        "// trailing \\\n#define A 1\nfloat f() { return A; }\n",
        &[]
    )
    .is_some());
}

#[test]
fn the_lock_names_the_first_directive_in_the_way() {
    let named = |source: &str| {
        let lock = lock(source, &[]).unwrap();
        (lock.line, lock.directive)
    };
    assert!(lock("#pragma language glsl3\n", &[]).is_none());
    assert_eq!(
        named("#pragma language glsl3\n/* a\n b */\n  #line 7 // c\n"),
        (4, "#line 7 // c".into())
    );
    // A stage block is blamed only when it is the only obstacle.
    let staged = "#ifdef VERTEX\nextern float a;\n#endif\n";
    assert_eq!(named(staged), (1, "#ifdef VERTEX".into()));
    assert_eq!(named(&format!("{staged}#line 7\n")), (4, "#line 7".into()));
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
    let source = "#ifdef VERTEX\nextern float sway;\nfloat lean(float x) { return x * sway; }\nvec4 position(mat4 transform, vec4 pos)\n{\n    return transform * pos * 0.75;\n}\n#endif\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(uv.x, uv.y, 0.25, 1.0);\n}\n#endif\n";
    assert!(edit_graph(source, None).unwrap().lock.is_none());
    let reason = "sway is declared inside #ifdef VERTEX on line 1";
    refuses(check(source, "0.25", "sway"), &[reason]);
    refuses(
        check(source, "0.25", "lean(0.25)"),
        &["lean is declared inside"],
    );
    // The canvas never offers them there, and offers them in their own stage.
    let graph = edit_graph(source, None).unwrap();
    let at = |name: &str| {
        let found = |n: &crate::shader_graph::GraphNode| {
            n.function.as_ref().is_some_and(|f| f.name == name)
        };
        graph.nodes.iter().position(found).unwrap()
    };
    let sway = graph.nodes.iter().find_map(|n| n.uniform.as_ref()).unwrap();
    assert!(sway.connectable);
    assert_eq!(sway.shadowed, [at("effect")].into());
    let lean = graph.nodes[at("lean")].function.as_ref().unwrap();
    assert_eq!(lean.outside, [at("effect")].into());
    assert!(connect(source, "extern float sway;", "0.75")
        .unwrap()
        .contains("pos * sway"));
    // A helper call in a block takes wires like any other call.
    let called = source.replace("pos * 0.75", "pos * lean(0.5)");
    let edited = connect(&called, "extern float sway;", "0.5").unwrap();
    assert!(edited.contains("pos * lean(sway)"));
    let writes = called.replace("return x * sway;", "VaryingColor.a = x; return x;");
    let graph = unlocked(&writes);
    let target = graph
        .nodes
        .iter()
        .find(|n| n.id == id(&writes, &graph, "0.5"))
        .unwrap();
    assert!(!crate::shader_graph::subgraph::input_statement(
        &writes, &graph, target
    ));
    // Outside the block, both stages can read it.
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
fn each_stage_can_declare_the_same_uniform_and_varying() {
    let source = "#ifdef VERTEX\nextern float time;\nvarying float glow;\nvec4 position(mat4 transform, vec4 pos)\n{\n    glow = time;\n    return transform * pos;\n}\n#endif\n#ifdef PIXEL\nextern float time;\nvarying float glow;\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float a = glow * 0.5;\n    return vec4(sin(time), a, 0.25, 1.0);\n}\n#endif\n#ifdef PIXEL\nfloat late(float x) { return x * 0.125; }\n#endif\n";
    let graph = edit_graph(source, None).unwrap();
    assert!(graph.lock.is_none());
    let reads: Vec<_> = graph
        .nodes
        .iter()
        .filter_map(|n| n.uniform_source)
        .collect();
    assert_eq!(reads.len(), 2);
    assert_ne!(reads[0], reads[1], "each stage reads its own declaration");
    let glow = graph
        .nodes
        .iter()
        .rfind(|n| &source[n.bytes.clone()] == "glow");
    assert_eq!(glow.unwrap().socket.unwrap().ty, "float");
    let edited = connect(source, "extern float time;", "0.25").unwrap();
    assert!(edited.contains("a, time, 1.0)"));
    // Renaming one would leave the other stage with a different uniform.
    let time = graph.nodes.iter().rfind(|n| n.uniform.is_some()).unwrap();
    let rename = crate::shader_graph::ParameterEdit {
        kind: "rename".into(),
        name: "clock".into(),
        ty: "float".into(),
        values: vec![],
    };
    let renamed = shader_graph_edit(source, &time.id, GraphAction::Parameter(&rename), None);
    assert!(renamed.is_err());
    // A third block for the same stage sees what the second declared, but a
    // new declaration around both blocks would repeat it.
    assert!(check(source, "0.125", "time").is_ok());
    refuses(
        check(
            source,
            "#ifdef VERTEX\n",
            "extern float time;\n#ifdef VERTEX\n",
        ),
        &["time is already declared"],
    );
}

#[test]
fn a_stage_block_locks_only_when_it_is_unclear() {
    let pixel = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 px) { return c; }";
    let locked = |source: &str| {
        edit_graph(source, None)
            .unwrap()
            .lock
            .map(|l| (l.line, l.reason))
    };
    for source in [
        format!(
            "#ifdef PIXEL // the look\nextern float a;\nconst float B = 1.0;\n{pixel}\n#endif\n"
        ),
        format!("#ifdef VERTEX\nvarying vec2 a;\n#endif\n{pixel}\n"),
        format!("#ifdef PIXEL\n#ifdef GLOW\n#endif\n{pixel}\n#endif\n"),
    ] {
        assert_eq!(locked(&source), None, "{source}");
    }
    for (source, line) in [
        (format!("#ifdef VERTEX\n{pixel}\n#endif\n"), 1),
        (
            format!("#ifdef PIXEL\n{pixel}\n#else\nfloat a;\n#endif\n"),
            1,
        ),
        (format!("#ifdef \\\n PIXEL\n{pixel}\n#endif\n"), 1),
        (format!("#ifndef MOBILE\n{pixel}\n#endif\n"), 1),
        (
            format!("float a;\n#ifdef PIXEL\n#if A > 1\n{pixel}\n#endif\n#endif\n"),
            3,
        ),
    ] {
        assert_eq!(locked(&source).unwrap().0, line, "{source}");
    }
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
        "#define GLOW (uv.x++)",
        "    return vec4(uv.x * GLOW, uv.y, 0.25, 1.0);",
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

#[test]
fn number_macros_leave_connections_editable() {
    let body = "    return vec4(uv.x, 0.25, 0.5, 1.0);";
    for directives in [
        "#define PI 3.14159 // half a turn",
        "#define TAU (2.0 * 3.14)",
        "#define TAU (PI * 2.0)\n#define PI 3.14",
        "#define A -2.\n#define B A\n#define C (B - -A)",
        "#define SMALL 1e-5\n#define COUNT 8",
        "#define SUM 0.2 + 0.3",
        "#ifdef PIXEL\n#define PI 3.14\n#endif",
        "#define F(a) 1.0",
        "#define A 1.0 \\\n + 2.0",
        "#define CENTRE vec2(0.5, 0.5)",
        "#define EASE(a, b, t) smoothstep(a, b, t)\n#define SOFT(t) EASE(0.0, 1.0, t)",
        "#define round(x) floor((x) + 0.5)",
        "extern number rate;\n#define PEAK .5*rate",
        "extern number time;\n#define NOW time\nfloat g(float x) { return x; }\nfloat f() { return g(NOW); }",
        "#define RED(v) v.r\nfloat f(vec4 c) { return RED(c); }",
    ] {
        assert_eq!(
            edit_graph(&shader(directives, body), None).unwrap().lock,
            None,
            "{directives}"
        );
    }
    for (directives, used, line) in [
        ("#define PI 3.14\n#undef PI\n#define PI 3.0", "PI", 1),
        ("#define A (B)\n#define B (A)", "A", 1),
        ("#define x 2.0", "uv.x", 1),
        ("#define uv 2.0", "uv.x", 1),
        ("#define sin 2.0", "sin", 1),
        ("#define love_Time 2.0", "love_Time", 1),
        ("#define float 2.0", "1.0", 1),
        ("#define PIXEL", "1.0", 1),
        ("#define CALL()", "CALL()", 1),
        ("#define A (1.0", "A)", 1),
        ("#define A 1.0--1.0", "A", 1),
        ("#undef PI", "PI", 1),
        ("#define TURN(p, a) p = p * cos(a);", "TURN(uv, 1.0)", 1),
        // A write to `level` would look like a write to another name.
        ("float level;\n#define GAIN level", "GAIN = 1.0", 2),
        ("#define RED(v) v.r", "RED(color) += 1.0", 1),
        (
            "#define ID(v) (v)\nvoid g(inout float x) { x++; }",
            "g(ID(uv.x))",
            1,
        ),
        ("#define SET(p) p = 1.0", "SET(uv.x)", 1),
        ("#define NEXT(p) p++", "NEXT(uv.x)", 1),
        ("#define GET(c) uv.c", "GET(x)", 1),
        ("#define CALL(f) f(1.0)", "CALL(sin)", 1),
        ("#define ANY(...) 1.0", "ANY(1.0)", 1),
        ("#define JOIN(a, b) a##b", "JOIN(u, v)", 1),
        ("#define PAIR 1.0, 2.0", "vec2(PAIR)", 1),
        ("#define OPEN vec2(1.0,", "OPEN 1.0)", 1),
        (
            "float f(inout float x) { x += 1.0; return x; }\n#define F f(uv.x)",
            "F",
            2,
        ),
        (
            "float sin(inout float x) { return x; }\n#define S(x) sin(x)",
            "S(uv.x)",
            2,
        ),
        ("#define F(x) missing(x)", "F(1.0)", 1),
    ] {
        let body = format!("    {used};\n{body}");
        let lock = edit_graph(&shader(directives, &body), None).unwrap().lock;
        assert_eq!(lock.map(|l| l.line), Some(line), "{directives}");
    }
    // A macro that nothing uses cannot change the graph.
    for unused in [
        "#define TURN(p, a) p = p * cos(a);",
        "#define GLOW\n#if defined(GLOW) && 1\nextern number glow;\n#endif",
    ] {
        let lock = edit_graph(&shader(unused, body), None).unwrap().lock;
        assert_eq!(lock, None, "{unused}");
    }
}

#[test]
fn macros_give_the_type_they_calculate() {
    let macros = Macros::read(
        "#define A 2\n#define B (A * 1.5)\n#define C (1.0)*(2.0)\n#define D (2u + 1)\n\
         #define MIDDLE vec2(0.5, B) // the middle\n#define EDGE MIDDLE.x\n\
         #define EASE(a, b, t) smoothstep(a, b, t)\n#define ROUND(x) floor((x) + 0.5)\n\
         #define TWICE(x) (x * 2.0)\n#define SQUARE(x) ((x) * (x))\n#define LOOSE(x) (x) + 1.0\n\
         #define NEST(x) ROUND(SQUARE(x))\n#define SKIP(x) 1.0\n#define T (speed \\\n * 2.0)\n",
    );
    assert_eq!(macros.value("A"), Some("int"));
    assert_eq!(macros.value("B"), Some("float"));
    assert_eq!(macros.value("MIDDLE"), Some("vec2"));
    assert_eq!(macros.value("EDGE"), Some("float"));
    for unknown in ["C", "D", "T", "ROUND", "MISSING"] {
        assert_eq!(macros.value(unknown), None, "{unknown}");
    }
    let (simple, sum) = (("float", true), ("float", false));
    assert_eq!(
        macros.call("EASE", &[simple, sum, ("vec3", true)]),
        Some("vec3")
    );
    assert_eq!(macros.call("EASE", &[simple, simple]), None);
    assert_eq!(macros.call("ROUND", &[("vec2", false)]), Some("vec2"));
    // `TWICE(a + b)` is `a + b * 2.0`, and `LOOSE(x) * y` is `x + 1.0 * y`.
    assert_eq!(macros.call("TWICE", &[simple]), Some("float"));
    assert_eq!(macros.call("TWICE", &[sum]), None);
    assert_eq!(macros.call("LOOSE", &[simple]), None);
    assert_eq!(macros.call("NEST", &[sum]), Some("float"));
    assert!(macros.connects("EASE", 0) && macros.connects("ROUND", 0));
    for name in ["TWICE", "SQUARE", "NEST", "SKIP"] {
        assert!(!macros.connects(name, 0), "{name}");
    }
    let typed = macros.with([("speed".to_owned(), "float")].into());
    assert_eq!(typed.value("T"), Some("float"));
}

#[test]
fn a_number_macro_is_a_source_wherever_it_is_defined() {
    let source = "#define PI 3.14159\n#define TAU (PI * 2.0)\nfloat wave(float x)\n{\n    return x * 0.75;\n}\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float a = sin(uv.x * TAU);\n    float b = a * 0.25;\n    return vec4(a, b, 0.5, 1.0);\n}\n";
    // In the same function, and in an earlier one.
    for (to, after) in [
        ("0.25", "a * TAU"),
        ("0.75", "x * TAU"),
        ("0.5", "b, TAU, 1.0"),
    ] {
        assert!(connect(source, "TAU", to).unwrap().contains(after));
    }
    // Its definition is a source too, so a macro needs no earlier use.
    assert!(connect(source, "#define PI 3.14159\n", "0.25")
        .unwrap()
        .contains("a * PI"));
    // An operation on the macro's own wire.
    assert!(act(source, "TAU", GraphAction::InsertWire("sin"))
        .unwrap()
        .contains("sin(TAU)"));
    // Not before its definition, or before one that it is built from.
    let late = source
        .replacen("#define PI 3.14159\n", "", 1)
        .replace("vec4 effect", "#define PI 3.14159\nvec4 effect");
    assert!(connect(&late, "TAU", "0.25").is_ok());
    refuses(
        connect(&late, "TAU", "0.75"),
        &["PI on line", "does not always apply here"],
    );
    // A stage's macro stays in that stage.
    let staged = "#ifdef VERTEX\n#define SWAY 2.0\nvec4 position(mat4 transform, vec4 pos)\n{\n    pos.x = pos.x * SWAY;\n    return transform * pos;\n}\n#endif\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    return vec4(uv, 0.25, 1.0);\n}\n#endif\n";
    refuses(connect(staged, "SWAY", "0.25"), &["SWAY on line 2"]);
    // Without parentheses the card would not show what GLSL calculates.
    let open = shader(
        "#define SUM 0.2 + 0.3",
        "    float a = uv.x * SUM;\n    return vec4(a, uv.y, 0.25, 1.0);",
    );
    let graph = edit_graph(&open, None).unwrap();
    let sum = graph
        .nodes
        .iter()
        .rfind(|n| &open[n.bytes.clone()] == "SUM")
        .unwrap();
    assert!(sum.macro_invocation && sum.constant.is_none() && sum.socket.is_none());
    refuses(check(&open, "0.25", "SUM"), &["SUM on line 1"]);
    let dotted = shader("#define x 2.0", "    return vec4(0.25);");
    assert!(check(&dotted, "0.25", "uv.x").is_err());
}

#[test]
fn a_number_macro_is_a_control() {
    let source = shader(
        "#define PI 3.14 // half\r\n#define COUNT (-8)\r\n#define TAU (PI * 2.0)",
        "    return vec4(PI, uv.x * PI, TAU, 1.0);",
    );
    let graph = edit_graph(&source, None).unwrap();
    let controls = crate::shader_graph::controls(&source, &graph);
    let named = |text: &str| {
        controls.iter().find(|c| {
            let n = &graph.nodes[c.node];
            n.kind == "preproc_arg" && &source[n.bytes.clone()] == text
        })
    };
    let pi = named("3.14").unwrap();
    assert_eq!((pi.ty, pi.uses.len(), pi.exposable), ("float", 2, false));
    let count = named("-8").unwrap();
    assert_eq!((count.ty, count.uses.len()), ("int", 0));
    assert_eq!(
        controls
            .iter()
            .filter(|c| graph.nodes[c.node].kind == "preproc_arg")
            .count(),
        2
    );
    let set = |node: usize, value: &str| {
        let edit = crate::shader_graph::ParameterEdit {
            kind: "set".into(),
            name: String::new(),
            ty: String::new(),
            values: vec![Some(value.into())],
        };
        let patch = shader_graph_edit(
            &source,
            &graph.nodes[node].id,
            GraphAction::Parameter(&edit),
            None,
        )?;
        let mut edited = source.clone();
        edited.replace_range(patch.bytes, &patch.new_text);
        Ok::<_, String>(edited)
    };
    assert!(set(pi.node, "3.0")
        .unwrap()
        .starts_with("#define PI 3.0 // half\r\n"));
    assert!(set(count.node, "12")
        .unwrap()
        .contains("#define COUNT (12)\r\n"));
    assert!(set(count.node, "1.5").is_err());
    assert!(set(pi.node, "3").is_err());
}

#[test]
fn other_value_macros_connect_like_number_macros() {
    let source = shader(
        "extern number rate;\n#define MIDDLE vec2(0.5, 0.5)\n#define SPEED (rate * 2.0)\n#define PEAK .5*rate",
        "    float a = uv.x * SPEED;\n    float b = uv.y * PEAK;\n    vec2 d = uv - MIDDLE;\n    return vec4(d * 0.75, a, 0.25);",
    );
    let graph = unlocked(&source);
    let typed = |text: &str| {
        let mut uses = graph.nodes.iter();
        let found = uses.rfind(|n| n.kind == "identifier" && &source[n.bytes.clone()] == text);
        found.unwrap().socket.map(|s| s.ty)
    };
    assert_eq!(typed("MIDDLE"), Some("vec2"));
    assert_eq!(typed("SPEED"), Some("float"));
    assert_eq!(typed("PEAK"), None);
    assert!(connect(&source, "SPEED", "0.25")
        .unwrap()
        .contains("a, SPEED)"));
    assert!(connect(&source, "MIDDLE", "uv").is_ok());
    // A statement with an unresolved macro keeps its other connections.
    assert!(connect(&source, "extern number rate;", "uv.y")
        .unwrap()
        .contains("rate * PEAK"));
    // A uniform that is declared later does not exist here yet.
    let late = source.replacen("extern number rate;\n", "", 1).replace(
        "vec4 effect",
        "float lift(float x)\n{\n    return x * 0.375;\n}\nextern number rate;\nvec4 effect",
    );
    refuses(connect(&late, "SPEED", "0.375"), &["SPEED on line", "rate"]);
}

#[test]
fn function_macros_connect_inputs_they_use_once() {
    let source = shader(
        "#define EASE(a, b, t) smoothstep(a, b, t)\n#define SQUARE(v) ((v) * (v))\n#define TWICE(v) (v * 2.0)",
        "    float a = EASE(0.125, 0.875, uv.x);\n    float b = SQUARE(uv.y * 0.375);\n    float d = TWICE(0.625);\n    return vec4(a, b, d, 0.25);",
    );
    let graph = unlocked(&source);
    let node = |text: &str| {
        let mut all = graph.nodes.iter();
        all.rfind(|n| &source[n.bytes.clone()] == text).unwrap()
    };
    let ease = node("EASE(0.125, 0.875, uv.x)");
    assert_eq!(ease.socket.unwrap().ty, "float");
    assert_eq!(ease.parameters.as_deref().unwrap(), ["a", "b", "t"]);
    assert_eq!(node("SQUARE(uv.y * 0.375)").socket.unwrap().ty, "float");
    // The output, an input, and a value beside each macro.
    assert!(connect(&source, "EASE(0.125, 0.875, uv.x)", "0.25").is_ok());
    assert!(connect(&source, "a", "0.25").unwrap().contains("b, d, a)"));
    assert!(act(&source, "0.125", GraphAction::InsertWire("sin"))
        .unwrap()
        .contains("EASE(sin(0.125), 0.875, uv.x)"));
    assert!(act(
        &source,
        "EASE(0.125, 0.875, uv.x)",
        GraphAction::InsertWire("sin")
    )
    .unwrap()
    .contains("sin(EASE(0.125, 0.875, uv.x))"));
    // SQUARE would calculate these twice, and TWICE would split a sum.
    for sealed in ["uv.y", "0.375", "uv.y * 0.375", "0.625"] {
        let n = node(sealed);
        assert!(!n.expression_input && !n.socket.unwrap().input, "{sealed}");
        for action in [GraphAction::InsertWire("sin"), GraphAction::Disconnect] {
            let result = shader_graph_edit(&source, &n.id, action, None);
            assert!(result.is_err(), "{sealed}");
        }
    }
    // Their numbers still have controls.
    let edit = GraphAction::Replace("0.5");
    assert!(shader_graph_edit(&source, &node("0.625").id, edit, None).is_ok());
}

#[test]
fn conditions_around_statements_leave_the_rest_editable() {
    let source = shader(
        "#ifdef GLOW\nextern number glow;\n#endif",
        "    float a = uv.x * 0.5;\n    float still = uv.y * 0.25;\n#ifdef GLOW\n    a += glow;\n    float extra = a * 0.75;\n#else\n    a = a * 2.0;\n#endif\n    float b = a * 0.375;\n    return vec4(a, b, 0.125, 1.0);",
    );
    unlocked(&source);
    // Before, after and around the block.
    for (from, to, after) in [
        ("uv.y * 0.25", "0.375", "a * still"),
        ("a * 0.375", "0.125", "vec4(a, b, b, 1.0)"),
        ("a", "0.125", "vec4(a, b, a, 1.0)"),
    ] {
        assert!(
            connect(&source, from, to).unwrap().contains(after),
            "{from}"
        );
    }
    assert!(act(&source, "uv.x", GraphAction::InsertWire("sin")).is_ok());
    // A block can change `a`, so its first value is not the one after it.
    let graph = edit_graph(&source, None).unwrap();
    let chain: Chain = serde_json::from_value(serde_json::json!({
        "root": {"from": id(&source, &graph, "uv.x * 0.5"), "output": "out"}, "nodes": []
    }))
    .unwrap();
    let target = id(&source, &graph, "0.375");
    let moved = shader_graph_edit(&source, target, GraphAction::Chain(&chain), None);
    refuses(moved.map(|p| p.new_text), &["may have changed"]);
    // Nothing from a block leaves it, also when the block declares an extern.
    assert!(check(&source, "0.125", "glow").is_err());
    assert!(check(&source, "0.125", "extra").is_err());
    // Removing or renaming `a` would break the branch that uses it.
    let first = id(&source, &graph, "uv.x * 0.5");
    let rename = GraphAction::RenameResult("other");
    assert!(shader_graph_edit(&source, first, rename, None).is_err());
    let local = graph.nodes.iter().find(|n| n.kind == "local_declaration");
    let ids = [local.unwrap().id.clone()];
    assert!(shader_graph_edit(&source, &ids[0], GraphAction::Remove(&ids), None).is_err());

    // A condition has to surround whole statements.
    let body = "    float a = uv.x\n#ifdef GLOW\n        * 2.0\n#endif\n        * 0.5;\n    return vec4(a, uv.y, 0.25, 1.0);";
    let split = shader("", body);
    let graph = edit_graph(&split, None).unwrap();
    assert!(graph.incomplete || graph.lock.is_some());
    assert!(graph.nodes.iter().all(|n| n.socket.is_none()));
}

#[test]
fn a_function_in_a_condition_is_not_a_built_in() {
    let source = shader(
        "#ifdef OLD\nfloat fract(float x) { return x - floor(x); }\n#endif",
        "    float a = fract(uv.x);\n    return vec4(a, uv.y, 0.25, 1.0);",
    );
    let graph = unlocked(&source);
    let mut calls = graph.nodes.iter().filter(|n| n.kind == "function_call");
    let fract = calls
        .find(|n| source[n.bytes.clone()].starts_with("fract"))
        .unwrap();
    assert!(fract.builtin.is_none() && !fract.socket.is_some_and(|s| s.input));
    assert!(act(&source, "uv.y", GraphAction::InsertWire("sin")).is_ok());
}

#[test]
fn precision_macros_read_like_the_word_they_choose() {
    let directives = "#if defined(VERTEX) || __VERSION__ > 100\n#define PRECISION highp\n#else\n#define PRECISION mediump\n#endif\n#define STATIC\nextern PRECISION number rate;\nextern PRECISION vec2 size;";
    let body = "    STATIC PRECISION float a = uv.x * 0.5;\n    return vec4(a, rate, size.x, 1.0);";
    let source = shader(directives, body).replace("vec2 uv", "PRECISION vec2 uv");
    let graph = unlocked(&source);
    let uniform = |name: &str| {
        let mut all = graph.nodes.iter().filter_map(|n| n.uniform.as_ref());
        all.find(|u| u.name == name).map(|u| u.ty.clone())
    };
    assert_eq!(uniform("size").as_deref(), Some("vec2"));
    assert!(connect(&source, "extern PRECISION number rate;", "0.5")
        .unwrap()
        .contains("uv.x * rate"));
    assert!(act(&source, "size.x", GraphAction::InsertWire("sin"))
        .unwrap()
        .contains("vec4(a, rate, sin(size.x), 1.0)"));
    // Every other definition has to be a precision as well.
    let mixed = source.replace("mediump", "2.0");
    let graph = edit_graph(&mixed, None).unwrap();
    assert!(graph.incomplete || graph.lock.is_some());
}

#[test]
fn each_branch_can_define_a_macro() {
    let body = "    float a = GAIN(uv.x) * 0.5;\n    return vec4(a, uv.y, 0.25, 1.0);";
    let source = shader(
        "#ifdef SOFT\n#define GAIN(v) sqrt(v)\n#elif defined(HARD)\n#define GAIN(v) pow(v, 4.0)\n#else\n#define GAIN(v) v\n#endif",
        body,
    );
    unlocked(&source);
    assert!(act(&source, "0.5", GraphAction::InsertWire("sin"))
        .unwrap()
        .contains("GAIN(uv.x) * sin(0.5)"));
    // One after the other is a redefinition, not a choice.
    let again = source.replace("#else\n", "#endif\n#ifdef SOFT\n");
    assert!(edit_graph(&again, None).unwrap().lock.is_some());
    // The usual guard around a constant always leaves it defined.
    let guarded = shader(
        "#ifndef PI\n#define PI 3.14\n#endif",
        "    return vec4(uv.x * PI, uv.y, 0.25, 1.0);",
    );
    assert!(connect(&guarded, "PI", "0.25")
        .unwrap()
        .contains("uv.y, PI,"));
    let optional = guarded.replace("#ifndef PI", "#ifdef WIDE");
    refuses(
        connect(&optional, "PI", "0.25"),
        &["does not always apply here"],
    );
}

#[test]
fn macros_that_call_helpers_are_calls() {
    let source = shader(
        "float grow(float x)\n{\n    return x * 2.0;\n}\n#define GROWN(v) grow(v)",
        "    float a = GROWN(uv.x) * 0.5;\n    float b = uv.y * 0.75;\n    return vec4(a, b, 0.25, 1.0);",
    );
    let graph = unlocked(&source);
    let call = graph
        .nodes
        .iter()
        .rfind(|n| source[n.bytes.clone()].starts_with("GROWN(uv"))
        .unwrap();
    assert!(call.parameters.is_none() && !call.pure_macro && call.socket.is_none());
    assert!(act(&source, "0.75", GraphAction::InsertWire("sin")).is_ok());
    // Like a call to `grow`, it keeps its whole statement as it is.
    let half = graph
        .nodes
        .iter()
        .find(|n| &source[n.bytes.clone()] == "0.5")
        .unwrap();
    let edit = shader_graph_edit(&source, &half.id, GraphAction::InsertWire("sin"), None);
    assert!(edit.is_err());
}

/// Macros, stage blocks and conditions together. `FLAGS` are the names that a
/// game could define.
const LAYERED: &str = "#define SCALE 0.75\n#define MIDDLE vec2(0.5, 0.5)\n#define EASE(low, high, t) smoothstep(low, high, t)\n#define SQUARE(v) ((v) * (v))\n#ifdef SOFT\n#define EDGE 0.25\n#else\n#define EDGE 0.01\n#endif\n#ifdef GL_ES\n#define PRECISION mediump\n#else\n#define PRECISION\n#endif\nvarying vec2 bent;\n\n#ifdef VERTEX\nfloat lean(float x)\n{\n    return x * SCALE;\n}\n\nvec4 position(mat4 transform, vec4 pos)\n{\n    float push = lean(VertexTexCoord.y * 0.5);\n#ifdef WIDE\n    push = push * 2.0;\n#endif\n    bent = VertexTexCoord.xy * SCALE;\n    pos.x = pos.x + push;\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    PRECISION float shade = EASE(EDGE, 0.9, uv.x) * 0.5;\n    vec2 away = uv - MIDDLE;\n#ifdef WIDE\n    float extra = SQUARE(away.y) * 0.75;\n    shade = shade + extra;\n#else\n    shade = shade + away.x * 0.125;\n#endif\n    float tint = SQUARE(uv.y) + bent.x * 0.25;\n    float level = uv.x * 0.625 + uv.y * 0.625;\n    return vec4(shade, tint, level, 1.0) * color;\n}\n#endif\n";
const GUARDED: &str = "#ifndef STEPS\n#define STEPS 4\n#endif\n#if defined(SOFT) && STEPS > 2\n#define FADE(v) sqrt(v)\n#elif defined(WIDE)\n#define FADE(v) pow(v, 3.0)\n#else\n#define FADE(v) v\n#endif\n\nfloat tone(float x)\n{\n#ifdef WIDE\n    x = x * 0.5;\n#endif\n    return x + 0.0625;\n}\n#define TONED(v) tone(v)\n\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float bands = floor(uv.x * float(STEPS)) * 0.25;\n    float cool = TONED(uv.y) * 0.5;\n#if defined(SOFT) || defined(WIDE)\n    bands = bands * 0.5;\n#ifdef SOFT\n    bands = bands + uv.y * 0.25;\n#endif\n#endif\n    for (int i = 0; i < STEPS; i++)\n    {\n        cool = cool + uv.x * 0.03125;\n    }\n    float level = uv.x * 0.625 + uv.y * 0.625;\n    return vec4(FADE(bands), cool, level, 1.0) * color;\n}\n";
const FLAGS: [&str; 2] = ["SOFT", "WIDE"];

/// Every edit of each kind, spread over the shader, and whether it has to keep
/// the picture.
fn every_edit(source: &str) -> Vec<(String, bool)> {
    let graph = edit_graph(source, None).unwrap();
    assert!(graph.lock.is_none() && !graph.incomplete);
    let sockets: Vec<_> = graph.nodes.iter().filter(|n| n.socket.is_some()).collect();
    let mut edits = std::collections::BTreeMap::new();
    let mut counts = [0; 6];
    let mut add = |kind: usize, node: &str, action: GraphAction<'_>| {
        if let Ok(patch) = shader_graph_edit(source, node, action, None) {
            let mut edited = source.to_owned();
            edited.replace_range(patch.bytes, &patch.new_text);
            counts[kind] += 1;
            // The same text from two kinds keeps the picture if either does.
            *edits.entry(edited).or_default() |= kind < 2;
        }
    };
    let text = |node: &crate::shader_graph::GraphNode| &source[node.bytes.clone()];
    for node in &graph.nodes {
        add(0, &node.id, GraphAction::RenameResult("renamed"));
    }
    for (at, node) in sockets.iter().enumerate() {
        // Two equal numbers that share one value.
        for other in &sockets {
            if node.numeric && other.numeric && text(node) == text(other) {
                add(1, &node.id, GraphAction::Link(&other.id));
            }
        }
        add(2, &node.id, GraphAction::InsertWire("sin"));
        add(3, &node.id, GraphAction::Disconnect);
        add(
            4,
            &node.id,
            GraphAction::Remove(std::slice::from_ref(&node.id)),
        );
        for from in sockets.iter().skip(at % 3).step_by(3) {
            let chain: Chain = serde_json::from_value(serde_json::json!({
                "root": {"from": from.id, "output": "out"}, "nodes": []
            }))
            .unwrap();
            add(5, &node.id, GraphAction::Chain(&chain));
        }
    }
    assert!(counts.iter().all(|&n| n > 0), "{counts:?}");
    edits.into_iter().collect()
}

/// An edit has to compile in every configuration, not only the one on screen.
#[test]
#[ignore = "requires stock LÖVE and a graphics session"]
fn edits_compile_in_love_with_every_name_on_and_off() {
    use std::{env, fs, process::Command};
    let mut shaders = String::new();
    for source in [LAYERED, GUARDED] {
        shaders.push_str(&format!("{{source = [==[{source}]==], edits = {{\n"));
        for (edited, keeps) in every_edit(source) {
            shaders.push_str(&format!("{{[==[{edited}]==], {keeps}}},\n"));
        }
        shaders.push_str("}},\n");
    }
    let program = format!(
        r##"local shaders = {{{shaders}}}
local flags = {{"{}"}}
local g = love.graphics
local function draw(shader, sprite)
    local canvas = g.newCanvas(32, 32)
    g.setCanvas(canvas)
    g.clear(0, 0, 0, 0)
    g.setShader(shader)
    g.draw(sprite)
    g.setShader()
    g.setCanvas()
    return canvas:newImageData():getString()
end
function love.load()
    local white = love.image.newImageData(32, 32)
    white:mapPixel(function() return 1, 1, 1, 1 end)
    local sprite = g.newImage(white)
    local compiled, kept, failed = 0, 0, 0
    for _, shader in ipairs(shaders) do
        local pictures = {{}}
        for set = 0, 2 ^ #flags - 1 do
            local prefix = ""
            for bit, name in ipairs(flags) do
                if math.floor(set / 2 ^ (bit - 1)) % 2 == 1 then
                    prefix = prefix .. "#define " .. name .. " 1\n"
                end
            end
            local picture = draw(g.newShader(prefix .. shader.source), sprite)
            assert(not pictures[picture], "each configuration draws something else")
            pictures[picture] = true
            for _, edit in ipairs(shader.edits) do
                local ok, result = pcall(g.newShader, prefix .. edit[1])
                local problem = not ok and result
                if ok and edit[2] then
                    kept = kept + 1
                    if draw(result, sprite) ~= picture then
                        problem = "the picture changed"
                    end
                end
                compiled = compiled + (ok and 1 or 0)
                if problem then
                    failed = failed + 1
                    if failed < 4 then
                        print(problem, prefix .. edit[1])
                    end
                end
            end
        end
    end
    print(("EDITS compiled %d, kept %d pictures, failed %d"):format(compiled, kept, failed))
    love.event.quit()
end
"##,
        FLAGS.join("\", \"")
    );
    let dir = env::temp_dir().join(format!("tua-conditions-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("main.lua"), program).unwrap();
    let mut love = Command::new(env::var_os("TUA_LOVE_BIN").unwrap_or_else(|| "love".into()));
    love.arg(&dir);
    if cfg!(target_os = "macos") {
        love.args(["-ApplePersistenceIgnoreState", "YES"]);
    }
    let output = love.output().unwrap();
    fs::remove_dir_all(&dir).unwrap();
    let report = String::from_utf8_lossy(&output.stdout);
    println!("{report}");
    assert!(
        report.contains("failed 0"),
        "{report}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
