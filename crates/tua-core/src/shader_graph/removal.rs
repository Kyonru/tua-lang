//! Removal never guesses a range from a label. Inspect a fresh graph and
//! preserve every byte between independent replacements in the same edit.
use super::{chain, wires, GraphNode, ShaderGraph, ShaderPatch};
use std::collections::BTreeSet;

const UNSAFE: &str =
    "Cannot safely remove this source block. Check its references and side effects in GLSL.";
const OUTPUT: &str = "Keep the shader output. Connect a replacement before removing this value.";

fn check_effects(source: &str, graph: &ShaderGraph, node: &GraphNode) -> Result<(), &'static str> {
    // A typed expression can be the input to a call with out/inout parameters
    // or be evaluated inside an assignment. Never drop a user call or write.
    if graph.nodes.iter().any(|n| {
        node.bytes.contains(&n.bytes.start)
            && (n.macro_invocation && n.constant.is_none() && n.parameters.is_none()
                || (n.kind == "function_call"
                    && n.builtin.is_none()
                    && n.parameters.is_none()
                    && !super::ports::constructor(&source[n.bytes.clone()]))
                || matches!(
                    n.kind,
                    "assignment_expression" | "update_expression" | "comment"
                ))
    }) || source[node.bytes.clone()].contains("++")
        || source[node.bytes.clone()].contains("--")
    {
        return Err(UNSAFE);
    }
    Ok(())
}

fn local(source: &str, graph: &ShaderGraph, n: &GraphNode) -> Result<ShaderPatch, &'static str> {
    let nodes = &graph.nodes;
    let mut decl = n;
    while decl.kind != "local_declaration" {
        decl = &nodes[decl.parent.ok_or(UNSAFE)?];
    }
    let inside = |node: &&GraphNode| decl.bytes.contains(&node.bytes.start);
    let mut declarations = nodes
        .iter()
        .filter(inside)
        .filter(|child| child.kind == "declarator");
    let one = declarations.next().ok_or(UNSAFE)?;
    if declarations.next().is_some() {
        return Err(UNSAFE);
    }
    let mut children = nodes
        .iter()
        .filter(|child| child.parent.is_some_and(|p| nodes[p].id == one.id));
    let (_ty, Some(name), Some(value), None) = (
        children.next(),
        children.next(),
        children.next(),
        children.next(),
    ) else {
        return Err(UNSAFE);
    };
    check_effects(source, graph, value)?;
    let text = &source[decl.bytes.clone()];
    if name.kind != "identifier"
        || text.contains("/*")
        || text.contains("//")
        || !text.trim_end().ends_with(';')
        || (value.socket.is_none() && value.wire.is_none())
    {
        return Err(UNSAFE);
    }
    if nodes.iter().any(|other| {
        other.kind == "identifier"
            && other.id != name.id
            && source[other.bytes.clone()] == source[name.bytes.clone()]
    }) {
        return Err("This declaration still has references or a conflicting name. Disconnect its uses first.");
    }
    Ok(ShaderPatch {
        draft_ranges: Vec::new(),
        extracted_ranges: Vec::new(),
        mapped_nodes: Vec::new(),
        preserve_slots: false,
        bytes: decl.bytes.clone(),
        new_text: String::new(),
    })
}

fn replacement(
    source: &str,
    graph: &ShaderGraph,
    node: &GraphNode,
    edge: bool,
) -> Result<ShaderPatch, &'static str> {
    let mut outer = node;
    while let Some(parent) = outer
        .parent
        .map(|p| &graph.nodes[p])
        .filter(|p| p.kind == "parenthesized_expression")
    {
        outer = parent;
    }
    if outer.kind == "return_statement" || outer.socket.is_some_and(|s| s.boundary) {
        return Err(OUTPUT);
    }
    if node.uniform.is_some() {
        return Err("Keep uniform declarations and remove individual uses instead.");
    }
    if !edge
        && (node.kind == "local_declaration"
            || node.parent.is_some_and(|p| {
                graph.nodes[p].kind == "declarator"
                    && graph.nodes[p].bytes.end == node.bytes.end
                    && node.kind != "identifier"
            }))
    {
        return local(source, graph, node);
    }
    if node.wire.as_ref().is_some_and(|w| w.binding.is_some()) {
        return wires::unlink(source, graph, node);
    }
    node.socket.filter(|s| s.input).ok_or(UNSAFE)?;
    check_effects(source, graph, node)?;
    chain::disconnect(node)
}

pub(super) fn remove(
    source: &str,
    graph: &ShaderGraph,
    ids: &[String],
    edge: bool,
) -> Result<ShaderPatch, &'static str> {
    let selected: BTreeSet<_> = ids.iter().collect();
    if graph.incomplete
        || graph.truncated
        || graph.lock.is_some()
        || ids.is_empty()
        || ids.len() > 64
        || selected.len() != ids.len()
    {
        return Err(
            "Choose up to 64 operations in a complete shader without conditional directives.",
        );
    }
    let mut patches: Vec<ShaderPatch> = Vec::new();
    let mut count = 0;
    for n in graph.nodes.iter().filter(|n| selected.contains(&n.id)) {
        count += 1;
        if patches
            .last()
            .is_some_and(|p| p.bytes.start <= n.bytes.start && p.bytes.end >= n.bytes.end)
        {
            continue;
        }
        let patch = replacement(source, graph, n, edge)?;
        if patches
            .last()
            .is_some_and(|p| p.bytes.end > patch.bytes.start)
        {
            return Err(UNSAFE);
        }
        patches.push(patch);
    }
    if count != ids.len() {
        return Err("The selection changed. Select the nodes again.");
    }
    let start = patches[0].bytes.start;
    let end = patches.last().unwrap().bytes.end;
    let mut text = source[start..end].to_owned();
    for p in patches.into_iter().rev() {
        text.replace_range(p.bytes.start - start..p.bytes.end - start, &p.new_text);
    }
    if text == source[start..end] {
        return Err("This input already has its default value.");
    }
    wires::checked_patch(source, start..end, text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_graph::shader_graph;
    fn edit(shader: &str, labels: &[&str]) -> Result<String, &'static str> {
        let graph = shader_graph(shader, None).unwrap();
        let ids = labels
            .iter()
            .map(|label| {
                graph
                    .nodes
                    .iter()
                    .find(|n| {
                        &shader[n.bytes.clone()] == *label
                            && (n.socket.is_some()
                                || n.kind == "function_call"
                                || n.kind == "local_declaration")
                    })
                    .unwrap_or_else(|| panic!("missing {label}"))
                    .id
                    .clone()
            })
            .collect::<Vec<_>>();
        let patch = remove(shader, &graph, &ids, false)?;
        let mut result = shader.to_owned();
        result.replace_range(patch.bytes, &patch.new_text);
        Ok(result)
    }
    #[test]
    fn removal_preserves_comments_and_refuses_outputs_and_effects() {
        let shader = "float f(float x){return cos(sin(x)) /* keep */ + 0.5;}\r\n";
        assert_eq!(
            edit(shader, &["cos(sin(x))", "sin(x)", "0.5"]).unwrap(),
            "float f(float x){return 0.0 /* keep */ + 0.0;}\r\n"
        );
        assert!(edit(
            "vec4 effect(vec4 c, Image t, vec2 u, vec2 s){return (vec4(1.0));}",
            &["vec4(1.0)"]
        )
        .is_err());
        assert!(edit(
            "float g(inout float a){return a++;} float f(float a){return g(a);}",
            &["g(a)"]
        )
        .is_err());
        assert!(edit(
            "float f(float a){return sin(/* retain */ a);}",
            &["sin(/* retain */ a)"]
        )
        .is_err());
    }
    #[test]
    fn unused_return_does_not_make_a_helper_call_safe_to_delete() {
        for (helper, call) in [
            (
                "float pair(float v, out float k) { k = cos(v); return sin(v); }",
                "pair(x, k)",
            ),
            ("float pulse(float v) { discard; return v; }", "pulse(x)"),
            (
                "float pulse(float v) { discard; return v; }",
                "sin(pulse(x))",
            ),
        ] {
            let decl = format!("float ignored = {call};");
            let shader = format!("{helper} float f(float x) {{ float k; {decl} return x; }}");
            let shader = if call.starts_with("pair") {
                shader.replace("return x;", "return k;")
            } else {
                shader
            };
            for selection in [call, &decl] {
                assert_eq!(edit(&shader, &[selection]), Err(UNSAFE), "{selection}");
            }
        }
    }

    #[test]
    fn remove_only_an_unused_pure_declaration() {
        let shader = "float f(float x){float k = sin(x); return x;}";
        assert_eq!(
            edit(shader, &["float k = sin(x);"]).unwrap(),
            "float f(float x){ return x;}"
        );
        assert!(edit(
            &shader.replace("return x", "return k"),
            &["float k = sin(x);"]
        )
        .unwrap_err()
        .contains("references"));
    }
}
