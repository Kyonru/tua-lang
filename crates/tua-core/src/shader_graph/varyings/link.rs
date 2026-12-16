//! A stage link copies a value at the end of position(). It never moves
//! an expression, duplicates its evaluation or rewrites other pixel reads.
use super::super::{controls, sockets, wires, ShaderGraph, ShaderPatch};
use serde::Serialize;

const CONFIG: &str = "Use one position and one effect, unguarded or in separate #ifdef VERTEX and #ifdef PIXEL blocks.";
const WRITE: &str =
    "A write must reach every vertex path. Use a straight-line position with one final return.";
const TYPE: &str = "Choose a float or vec2 vertex value and a matching pixel input.";

#[derive(Serialize)]
pub struct StageLink {
    sources: Vec<VertexValue>,
    inputs: Vec<PixelInput>,
    reason: Option<&'static str>,
    #[serde(skip)]
    declaration: usize,
    #[serde(skip)]
    assignment: usize,
}

#[derive(Serialize)]
struct VertexValue {
    // A connection gesture must originate at this socket in this snapshot.
    node: Option<usize>,
    channel: &'static str,
    expression: String,
    ty: &'static str,
}

#[derive(Serialize)]
struct PixelInput {
    node: usize,
    ty: &'static str,
    local: Option<String>,
}

#[derive(Serialize)]
pub struct StageChanges {
    declaration: String,
    assignment: String,
    before: String,
    after: String,
}

pub fn stage_link(source: &str, graph: &ShaderGraph) -> Option<StageLink> {
    for entry in ["position", "effect"] {
        if !graph.nodes.iter().any(|n| {
            n.kind == "identifier"
                && n.parent
                    .is_some_and(|p| graph.nodes[p].kind == "function_declarator")
                && &source[n.bytes.clone()] == entry
        }) {
            return None;
        }
    }
    Some(analyze(source, graph).unwrap_or_else(|reason| StageLink {
        sources: vec![],
        inputs: vec![],
        reason: Some(reason),
        declaration: 0,
        assignment: 0,
    }))
}

fn analyze(source: &str, graph: &ShaderGraph) -> Result<StageLink, &'static str> {
    if !graph.stage_guards && !wires::simple_directives(source) {
        return Err(CONFIG);
    }
    if graph.incomplete || graph.truncated {
        return Err(CONFIG);
    }
    let nodes = &graph.nodes;
    let entry = |name, stage| {
        let mut matches = nodes.iter().enumerate().filter_map(|(i, n)| {
            n.function
                .as_ref()
                .filter(|f| f.name == name)
                .map(|f| (i, f))
        });
        let (i, f) = matches.next().ok_or(CONFIG)?;
        if matches.next().is_some() || sockets::stage(f) != stage {
            return Err(CONFIG);
        }
        Ok((i, f))
    };
    let (vertex, position) = entry("position", "vertex")?;
    let (pixel, _) = entry("effect", "pixel")?;
    let declaration = graph
        .nodes
        .iter()
        .find(|n| n.parent.is_none() && !matches!(n.kind, "comment" | "preproc_call"))
        .ok_or(CONFIG)?
        .bytes
        .start;
    let body = nodes
        .iter()
        .position(|n| n.parent == Some(vertex) && n.kind == "compound_statement")
        .ok_or(WRITE)?;
    let list = nodes
        .iter()
        .position(|n| n.parent == Some(body) && n.kind == "statement_list")
        .ok_or(WRITE)?;
    let mut statements = nodes
        .iter()
        .filter(|n| n.parent == Some(list) && n.kind != "comment");
    let last = statements
        .next_back()
        .filter(|n| n.kind == "return_statement")
        .ok_or(WRITE)?;
    if statements.any(|n| !matches!(n.kind, "local_declaration" | "expression_statement")) {
        return Err(WRITE);
    }
    let assignment = last.bytes.start;
    // A drag names the value at its initializer. A later write (including
    // through an out parameter) would copy a different value at the return.
    let mut last_write = std::collections::BTreeMap::new();
    for n in &nodes[body..] {
        if n.bytes.start >= assignment {
            break;
        }
        if n.kind == "identifier" && !sockets::proven_read(nodes, n) {
            last_write.insert(&source[n.bytes.clone()], n.bytes.start);
        }
    }
    let mut sources = vec![];
    let mut inputs = vec![];
    for (node, n) in nodes.iter().enumerate() {
        let Some(socket) = n
            .socket
            .filter(|s| matches!(s.ty, "float" | "vec2") && s.input)
        else {
            continue;
        };
        let local = socket
            .local
            .map(|j| source[nodes[j].bytes.clone()].to_owned());
        if socket.owner == vertex && socket.block == body && socket.statement < assignment {
            if let Some(expression) = local {
                if last_write
                    .get(expression.as_str())
                    .is_some_and(|&at| at >= n.bytes.end)
                {
                    continue;
                }
                sources.push(VertexValue {
                    node: Some(node),
                    channel: "out",
                    expression: expression.clone(),
                    ty: socket.ty,
                });
                if socket.ty == "vec2" {
                    for channel in ["x", "y"] {
                        sources.push(VertexValue {
                            node: Some(node),
                            channel,
                            expression: format!("{expression}.{channel}"),
                            ty: "float",
                        });
                    }
                }
            }
        } else if socket.owner == pixel
            && (n.numeric || matches!(n.kind, "identifier" | "field_expression"))
            && sockets::proven_read(nodes, n)
        {
            // A swizzle of a call or increment is not a simple read.
            if n.kind == "field_expression"
                && !source[n.bytes.clone()]
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
            {
                continue;
            }
            inputs.push(PixelInput {
                node,
                ty: socket.ty,
                local,
            });
        }
    }
    let parameter = nodes.iter().position(|n| {
        n.kind == "parameter_declaration"
            && n.socket
                .is_some_and(|s| s.owner == vertex && s.ty == "vec4")
    });
    if !last_write.contains_key(position.inputs[1].as_str()) {
        for (field, channel, ty) in [
            ("xy", "xy", "vec2"),
            ("x", "r", "float"),
            ("y", "g", "float"),
        ] {
            sources.push(VertexValue {
                node: parameter,
                channel,
                expression: format!("{}.{field}", position.inputs[1]),
                ty,
            });
        }
    }
    let accepted: std::collections::BTreeSet<_> = inputs.iter().map(|i| i.ty).collect();
    if !sources.iter().any(|s| accepted.contains(s.ty)) {
        return Err(TYPE);
    }
    Ok(StageLink {
        sources,
        inputs,
        reason: None,
        declaration,
        assignment,
    })
}

pub fn pass_varying(
    source: &str,
    graph: &ShaderGraph,
    from: &str,
    input: &str,
    name: &str,
) -> Result<(ShaderPatch, StageChanges), &'static str> {
    let link = analyze(source, graph)?;
    controls::check_result_name(graph, name)?;
    controls::check_name(source, graph, name)?;
    let value = link
        .sources
        .iter()
        .find(|v| v.expression == from)
        .ok_or(TYPE)?;
    let dest = link
        .inputs
        .iter()
        .find(|d| graph.nodes[d.node].id == input && d.ty == value.ty)
        .ok_or(TYPE)?;
    let use_site = graph.nodes[dest.node].bytes.clone();
    let changes = StageChanges {
        declaration: format!("varying {} {name};", value.ty),
        assignment: format!("{name} = {from};"),
        before: source[use_site.clone()].to_owned(),
        after: name.to_owned(),
    };
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let insert = |at: usize, line: &str| {
        let prefix = source[..at].rsplit('\n').next().unwrap_or_default();
        let indent = if prefix.trim().is_empty() { prefix } else { "" };
        (at..at, format!("{line}{newline}{indent}"))
    };
    let mut edits = [
        insert(link.declaration, &changes.declaration),
        insert(link.assignment, &changes.assignment),
        (use_site, name.to_owned()),
    ];
    edits.sort_by_key(|(range, _)| range.start);
    let bytes = edits[0].0.start..edits[2].0.end;
    let mut text = source[bytes.clone()].to_owned();
    for (range, replacement) in edits.into_iter().rev() {
        text.replace_range(
            range.start - bytes.start..range.end - bytes.start,
            &replacement,
        );
    }
    Ok((wires::checked_patch(source, bytes, text)?, changes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_graph::shader_graph;
    const SAMPLE: &str =
        include_str!("../../../../../examples/features/src/assets/stage-link.glsl");

    fn connect(src: &str, from: &str, target: &str, name: &str) -> Result<String, &'static str> {
        let graph = shader_graph(src, None)?;
        let link = analyze(src, &graph)?;
        let dest = link
            .inputs
            .iter()
            .find(|v| v.local.as_deref() == Some(target))
            .ok_or(TYPE)?;
        let (patch, _) = pass_varying(src, &graph, from, &graph.nodes[dest.node].id, name)?;
        let mut out = src.to_owned();
        out.replace_range(patch.bytes, &patch.new_text);
        Ok(out)
    }

    #[test]
    fn stage_guards_keep_syntax_indices_and_enable_local_edits() {
        use crate::shader_graph::{shader_graph_edit, GraphAction};
        let src = SAMPLE.replace('\n', "\r\n");
        let graph = shader_graph(&src, None).unwrap();
        assert!(graph.stage_guards);
        for (variable, stage) in [("gradient", "vertex"), ("band", "pixel")] {
            let init = graph
                .nodes
                .iter()
                .find(|n| {
                    n.socket
                        .and_then(|s| s.local)
                        .is_some_and(|i| &src[graph.nodes[i].bytes.clone()] == variable)
                })
                .unwrap();
            let socket = init.socket.unwrap();
            assert_eq!(socket.stage, stage);
            let guard = graph.nodes[socket.owner].parent.unwrap();
            assert_eq!(graph.nodes[guard].kind, "preproc_ifdef");
            let patch = shader_graph_edit(
                &src,
                &init.id,
                GraphAction::RenameResult("stageValue"),
                None,
            )
            .unwrap();
            let mut result = src.clone();
            result.replace_range(patch.bytes, &patch.new_text);
            let expected = src
                .replacen(&format!("vec2 {variable}"), "vec2 stageValue", 1)
                .replace(&format!("{variable}.y"), "stageValue.y")
                .replace(&format!("vec4({variable},"), "vec4(stageValue,");
            assert_eq!(result, expected);
        }
    }

    #[test]
    fn unsafe_guards_retain_source_without_structured_sockets() {
        for src in [
            SAMPLE.replace("#ifdef PIXEL", "#ifdef VERTEX"),
            SAMPLE.replace("#ifdef VERTEX", "#ifndef VERTEX"),
            SAMPLE.replace("#endif", "#else\nfloat other;\n#endif"),
            SAMPLE.replace("float height", "#ifdef EXTRA\n#endif\nfloat height"),
            format!("#define EXTRA 1\n{SAMPLE}"),
        ] {
            let g = shader_graph(&src, None).unwrap();
            assert!(!g.stage_guards);
            assert!(g.nodes.iter().all(|n| n.socket.is_none()));
            assert!(g
                .nodes
                .iter()
                .any(|n| n.kind == "preproc_ifdef" && n.editable));
        }
    }

    #[test]
    fn names_in_comments_and_parameters_do_not_offer_stage_link() {
        let src =
            "// position\nvec4 effect(vec4 c, Image im, vec2 uv, vec2 position) { return c; }";
        assert!(stage_link(src, &shader_graph(src, None).unwrap()).is_none());
    }

    #[test]
    fn stage_wire_reopens_with_the_exact_producer_channel_and_typed_read() {
        for (from, local, channel, ty) in [
            ("gradient", "band", "out", "vec2"),
            ("gradient.y", "blue", "y", "float"),
            ("height", "blue", "out", "float"),
        ] {
            let src = connect(SAMPLE, from, local, "linkValue").unwrap();
            let graph = shader_graph(&src, None).unwrap();
            let rows = super::super::varyings(&src, &graph);
            let row = &rows[0];
            let (producer, port) = row.route.unwrap();
            assert_eq!(port, channel);
            let info = analyze(&src, &graph).unwrap();
            assert!(info
                .sources
                .iter()
                .any(|s| s.node == Some(producer) && s.expression == from && s.channel == port));
            assert_eq!(graph.nodes[row.reads[0]].socket.unwrap().ty, ty);
            let duplicate = src.replace(
                "return transform",
                &format!("linkValue = {from}; return transform"),
            );
            let graph = shader_graph(&duplicate, None).unwrap();
            assert!(super::super::varyings(&duplicate, &graph)[0]
                .route
                .is_none());
        }
    }

    #[test]
    fn a_stage_wire_cannot_read_a_reassigned_producer() {
        for (from, write) in [
            ("gradient", "gradient.x = 0.0;"),
            ("gradient", "gradient = vec2(0.2);"),
            ("pos.xy", "pos.y += 0.2;"),
        ] {
            let src = SAMPLE.replace("return transform", &format!("{write} return transform"));
            assert_eq!(connect(&src, from, "band", "coord"), Err(TYPE));
            assert!(connect(&src, "height", "blue", "light").is_ok());
        }
    }

    #[test]
    fn guarded_link_preserves_original_and_exact_trivia() {
        for nl in ["\n", "\r\n"] {
            let src = SAMPLE.replace('\n', nl);
            let out = connect(&src, "gradient", "band", "meshUV").unwrap();
            assert_eq!(
                out,
                src.replace(
                    "#ifdef VERTEX",
                    &format!("varying vec2 meshUV;{nl}#ifdef VERTEX")
                )
                .replace(
                    "return transform",
                    &format!("meshUV = gradient;{nl}    return transform")
                )
                .replace("band = uv", "band = meshUV")
            );
            let g = shader_graph(&out, None).unwrap();
            let rows = super::super::varyings(&out, &g);
            let row = &rows[0];
            assert_eq!(
                (row.declarations.len(), row.writes.len(), row.reads.len()),
                (1, 1, 1)
            );
        }
    }

    #[test]
    fn reversed_entry_order_float_and_position_swizzles() {
        let source="vec4 effect(vec4 tint,Image tex,vec2 u,vec2 s){float val=0.4;return vec4(val);} vec4 position(mat4 m,vec4 v){float gain=v.x;return m*v;}";
        for from in ["gain", "v.y"] {
            let out = connect(source, from, "val", "light").unwrap();
            assert!(out.starts_with("varying float light;"));
            assert!(out.contains("float val=light;"));
            assert!(out.contains(&format!("light = {from};")));
        }
    }

    #[test]
    fn missing_writes_ambiguous_configs_and_unsafe_inputs_fail_closed() {
        for invalid in [
            "if (pos.x > 0.0) return transform * pos;",
            "if (pos.x > 0.0) return pos; return transform * pos;",
        ] {
            assert_eq!(
                connect(
                    &SAMPLE.replace("return transform * pos;", invalid),
                    "gradient",
                    "band",
                    "coord"
                ),
                Err(WRITE)
            );
        }
        for invalid in [
            SAMPLE.replace("#ifdef VERTEX", "#ifndef VERTEX"),
            SAMPLE.replace("#ifdef PIXEL", "#ifdef VERTEX"),
            SAMPLE.replace("#endif", "#else\nfloat gain;\n#endif"),
            format!("#define UV uv\n{SAMPLE}"),
        ] {
            assert!(connect(&invalid, "gradient", "band", "coord").is_err());
        }
        for name in [
            "uv",
            "gradient",
            "band",
            "float",
            "sin",
            "VERTEX",
            "VaryingColor",
            "VertexColor",
            "gl_Position",
            "pos.x",
            "a;",
        ] {
            assert!(connect(SAMPLE, "gradient", "band", name).is_err(), "{name}");
        }
        for from in ["pos", "pos.xyz", "gradient.x + 1.0", "height", "unknown"] {
            assert_eq!(connect(SAMPLE, from, "band", "flow"), Err(TYPE));
        }
    }
}
