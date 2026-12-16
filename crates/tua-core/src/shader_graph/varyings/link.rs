//! A stage link copies a value at the end of position(). It never moves
//! an expression, duplicates its evaluation or rewrites other pixel reads.
use super::super::{controls, shader_graph, sockets, wires, ShaderGraph, ShaderPatch};
use serde::Serialize;
use std::collections::BTreeMap;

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

// Only remove whole, positive, stage-specific guards for type analysis.
// Preserve byte offsets and check which entry each guard actually encloses.
fn unguard(source: &str, graph: &ShaderGraph) -> Result<Option<ShaderGraph>, &'static str> {
    if !source.contains('#') {
        return Ok(None);
    }
    let mut masked = source.to_owned();
    let mut found = false;
    for (i, n) in graph.nodes.iter().enumerate() {
        if !n.kind.starts_with("preproc_") {
            continue;
        }
        if n.parent.is_some() {
            return Err(CONFIG);
        }
        let raw = &source[n.bytes.clone()];
        if raw.trim() == "#pragma language glsl3" || raw.trim() == "#pragma language glsl1" {
            continue;
        }
        if n.kind != "preproc_ifdef" || !raw.ends_with("#endif") {
            return Err(CONFIG);
        }
        let head = raw.lines().next().ok_or(CONFIG)?;
        let expected = match head.trim_end() {
            "#ifdef VERTEX" => "position",
            "#ifdef PIXEL" => "effect",
            _ => return Err(CONFIG),
        };
        let mut children = graph.nodes[i + 1..]
            .iter()
            .take_while(|c| c.bytes.start < n.bytes.end)
            .filter(|c| c.parent == Some(i) && c.kind != "comment");
        let (Some(flag), Some(function), None) =
            (children.next(), children.next(), children.next())
        else {
            return Err(CONFIG);
        };
        if flag.kind != "identifier"
            || function.kind != "function_definition"
            || !graph.nodes[i + 1..]
                .iter()
                .take_while(|c| c.bytes.start < function.bytes.end)
                .any(|c| {
                    c.kind == "identifier"
                        && c.parent
                            .is_some_and(|p| graph.nodes[p].kind == "function_declarator")
                        && &source[c.bytes.clone()] == expected
                })
        {
            return Err(CONFIG);
        }
        masked.replace_range(
            n.bytes.start..n.bytes.start + head.len(),
            &" ".repeat(head.len()),
        );
        masked.replace_range(n.bytes.end - 6..n.bytes.end, "      ");
        found = true;
    }
    if !wires::simple_directives(&masked) || source.contains("\\\n") || source.contains("\\\r") {
        return Err(CONFIG);
    }
    if found {
        shader_graph(&masked, None).map(Some)
    } else {
        Ok(None)
    }
}

fn analyze(source: &str, original: &ShaderGraph) -> Result<StageLink, &'static str> {
    if original.incomplete || original.truncated {
        return Err(CONFIG);
    }
    let plain = unguard(source, original)?;
    let graph = plain.as_ref().unwrap_or(original);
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
        if matches.next().is_some() || sockets::stage(f) != stage || nodes[i].parent.is_some() {
            return Err(CONFIG);
        }
        Ok((i, f))
    };
    let (vertex, position) = entry("position", "vertex")?;
    let (pixel, _) = entry("effect", "pixel")?;
    let declaration = original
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
    let mut sources = vec![];
    let mut inputs = vec![];
    let original_indices: BTreeMap<_, _> = original
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| ((n.bytes.start, n.bytes.end, n.kind), i))
        .collect();
    for n in nodes {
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
                sources.push(VertexValue {
                    expression,
                    ty: socket.ty,
                });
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
            let node = *original_indices
                .get(&(n.bytes.start, n.bytes.end, n.kind))
                .ok_or(CONFIG)?;
            inputs.push(PixelInput {
                node,
                ty: socket.ty,
                local,
            });
        }
    }
    for (field, ty) in [("xy", "vec2"), ("x", "float"), ("y", "float")] {
        sources.push(VertexValue {
            expression: format!("{}.{field}", position.inputs[1]),
            ty,
        });
    }
    if inputs.is_empty() {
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
    // A stage guard may hide the entry signature from the original graph's
    // binding checks. Include the vertex attributes even in that case.
    controls::check_result_name(graph, name)?;
    controls::check_name(source, graph, name)?;
    if matches!(
        name,
        "VertexPosition" | "VaryingTexCoord" | "VaryingColor" | "MainTex"
    ) || super::super::catalog::supplied(name, "vertex").is_some()
    {
        return Err("Choose a name that LÖVE does not supply.");
    }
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
    fn names_in_comments_and_parameters_do_not_offer_stage_link() {
        let src =
            "// position\nvec4 effect(vec4 c, Image im, vec2 uv, vec2 position) { return c; }";
        assert!(stage_link(src, &shader_graph(src, None).unwrap()).is_none());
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
