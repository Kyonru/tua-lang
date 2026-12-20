//! Edits on a typed socket must survive a second projection before they leave core.
use super::{catalog::Operation, edit_graph, operations, GraphNode, ShaderGraph, ShaderPatch};

/// Only single-token substitutions. Distinguish infix precedence classes
/// so a replacement cannot absorb a neighbouring expression.
fn family(id: &str) -> Option<&'static str> {
    match id {
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "radians" | "degrees" | "abs"
        | "fract" | "floor" | "ceil" | "sign" | "sqrt" | "exp" | "min" | "max" | "pow" | "step"
        | "clamp" | "mix" | "smoothstep" => Some("builtin"),
        "add" | "subtract" | "addVec2" | "addVec3" | "addVec4" | "subtractVec2"
        | "subtractVec3" | "subtractVec4" => Some("sum"),
        "multiply" | "divide" | "multiplyVec2" | "multiplyVec3" | "multiplyVec4" | "divideVec2"
        | "divideVec3" | "divideVec4" => Some("product"),
        _ => None,
    }
}

pub(super) fn configure(items: &mut [Operation]) {
    for i in 0..items.len() {
        let op = &mut items[i];
        op.swappable = op.pure
            && matches!(op.inputs.as_slice(), [a,b] if a.ty == b.ty)
            && !op.constant
            && op.outputs.len() == 1;
        let op = &items[i];
        let Some(group) = family(op.id) else { continue };
        items[i].replacements = items
            .iter()
            .filter(|other| {
                other.id != op.id
                    && family(other.id) == Some(group)
                    && op.stage == other.stage
                    && op.pure
                    && other.pure
                    && op
                        .inputs
                        .iter()
                        .map(|p| p.ty)
                        .eq(other.inputs.iter().map(|p| p.ty))
                    && op
                        .outputs
                        .iter()
                        .map(|p| (&p.id, p.ty))
                        .eq(other.outputs.iter().map(|p| (&p.id, p.ty)))
            })
            .map(|other| other.id)
            .collect();
    }
}

fn operation(node: &GraphNode) -> Result<&'static Operation, &'static str> {
    let id = node.socket.and_then(|s| s.operation);
    operations()
        .iter()
        .find(|o| Some(o.id) == id)
        .ok_or("Choose a fully typed built-in operation.")
}

pub(super) fn replace(
    source: &str,
    graph: &ShaderGraph,
    node: &GraphNode,
    to: &str,
) -> Result<ShaderPatch, &'static str> {
    let op = operation(node)?;
    if !op.replacements.contains(&to) {
        return Err("Replacement must preserve every input and output.");
    }
    let (bytes, token) = if node.kind == "function_call" {
        (node.bytes.start..node.bytes.start + op.id.len(), to)
    } else {
        let tree = super::parse(source)?;
        let operator = tree
            .root_node()
            .descendant_for_byte_range(node.bytes.start, node.bytes.end)
            .and_then(|n| n.child_by_field_name("operator"))
            .ok_or("Select a binary operator.")?;
        let token = match family(to) {
            Some("sum") if to.starts_with("add") => "+",
            Some("sum") => "-",
            Some("product") if to.starts_with("multiply") => "*",
            Some("product") => "/",
            _ => return Err("Expected an arithmetic operation."),
        };
        (operator.byte_range(), token)
    };
    let mut proposed = source.to_owned();
    proposed.replace_range(bytes.clone(), token);
    let next = edit_graph(&proposed, None)?;
    if next.incomplete
        || next.truncated
        || graph.nodes.len() != next.nodes.len()
        || !next
            .nodes
            .iter()
            .any(|n| n.id == node.id && n.socket.and_then(|s| s.operation) == Some(to))
    {
        return Err("The replacement is shadowed or changes the surrounding expression.");
    }
    Ok(ShaderPatch {
        bytes,
        new_text: token.into(),
        preserve_slots: true,
        draft_ranges: vec![],
        extracted_ranges: vec![],
        mapped_nodes: vec![],
    })
}

// Reject every unrecognised evaluation, including user functions with
// out/inout parameters, assignments, increments and macro calls.
pub(super) fn pure_operand(nodes: &[GraphNode], children: &[Vec<usize>], i: usize) -> bool {
    let node = &nodes[i];
    if node.macro_invocation && node.constant.is_none() && node.parameters.is_none() {
        return false;
    }
    match node.kind {
        "identifier" | "number_literal" => true,
        "field_expression" => children[i]
            .first()
            .is_some_and(|&base| nodes[base].kind == "identifier"),
        "parenthesized_expression" | "argument_list" | "binary_expression" | "function_call" => {
            if node.kind == "function_call" && node.builtin.is_none() && node.parameters.is_none() {
                return false;
            }
            children[i]
                .iter()
                .all(|&j| pure_operand(nodes, children, j))
        }
        _ => false,
    }
}

pub(super) fn swap(
    source: &str,
    graph: &ShaderGraph,
    node: &GraphNode,
) -> Result<ShaderPatch, &'static str> {
    if !node.socket.is_some_and(|s| s.swappable) {
        return Err("Choose two compatible operands without side effects.");
    }
    let index = graph.nodes.iter().position(|n| n.id == node.id).unwrap();
    let parent = graph
        .nodes
        .iter()
        .position(|n| n.parent == Some(index) && n.kind == "argument_list")
        .unwrap_or(index);
    let mut args = graph
        .nodes
        .iter()
        .filter(|n| n.parent == Some(parent) && n.kind != "comment");
    let (Some(a), Some(b), None) = (args.next(), args.next(), args.next()) else {
        return Err("Select a two-input operation.");
    };
    let operand = |arg: &GraphNode| {
        let text = &source[arg.bytes.clone()];
        if node.kind == "binary_expression" && arg.kind == "binary_expression" {
            format!("({text})")
        } else {
            text.to_owned()
        }
    };
    let bytes = a.bytes.start..b.bytes.end;
    let new_text = format!(
        "{}{}{}",
        operand(b),
        &source[a.bytes.end..b.bytes.start],
        operand(a)
    );
    let mut proposed = source.to_owned();
    proposed.replace_range(bytes.clone(), &new_text);
    let next = edit_graph(&proposed, None)?;
    if next.incomplete
        || next.truncated
        || !next.nodes.get(index).is_some_and(|n| {
            n.id == node.id
                && n.socket
                    .is_some_and(|s| s.swappable && s.operation == node.socket.unwrap().operation)
        })
    {
        return Err("Swapping would change surrounding syntax.");
    }
    Ok(ShaderPatch {
        bytes,
        new_text,
        preserve_slots: false,
        draft_ranges: vec![],
        extracted_ranges: vec![],
        mapped_nodes: vec![(index, index)],
    })
}

#[cfg(test)]
mod tests {
    use crate::shader_graph::shader_graph;
    use crate::shader_graph::{shader_graph_edit, GraphAction};

    fn edit(source: &str, text: &str, action: GraphAction<'_>) -> Result<String, String> {
        let graph = shader_graph(source, None).unwrap();
        let node = graph
            .nodes
            .iter()
            .find(|n| &source[n.bytes.clone()] == text)
            .unwrap();
        let patch = shader_graph_edit(source, &node.id, action, None)?;
        let mut result = source.to_owned();
        result.replace_range(patch.bytes, &patch.new_text);
        Ok(result)
    }

    #[test]
    fn swap_respects_order_grouping_comments_and_side_effects() {
        for (before, after) in [
            ("a - b", "b - a"),
            ("a /* Keep */ - b", "b /* Keep */ - a"),
            ("a + b - a", "a - (a + b)"),
            ("pow(a, b)", "pow(b, a)"),
        ] {
            let src = format!("float f(float a, float b) {{ return {before}; }}");
            assert_eq!(
                edit(&src, before, GraphAction::SwapInputs).unwrap(),
                src.replace(before, after)
            );
        }
        for operand in ["a++", "(a = b)", "change(a)", "(a++)"] {
            let expr = format!("{operand} - b");
            let src = format!("float change(inout float a) {{return ++a;}} float f(float a, float b) {{return {expr};}}");
            assert!(edit(&src, &expr, GraphAction::SwapInputs).is_err());
        }
    }

    #[test]
    fn replace_keeps_the_local_trivia_and_every_use() {
        let src = "float f(float v) { float a = sin /* angle */ (v); return a + /* + */ a; }";
        let call = "sin /* angle */ (v)";
        assert_eq!(
            edit(src, call, GraphAction::ReplaceOperation("cos")).unwrap(),
            src.replace("sin", "cos")
        );
        assert_eq!(
            edit(
                src,
                "a + /* + */ a",
                GraphAction::ReplaceOperation("subtract")
            )
            .unwrap(),
            src.replace("a +", "a -")
        );
        for invalid in ["add", "split2", "float", "cos(v); return v"] {
            assert!(edit(src, call, GraphAction::ReplaceOperation(invalid)).is_err());
        }
        let shadow = format!("float cos(float x) {{return x;}} {src}");
        assert!(edit(&shadow, call, GraphAction::ReplaceOperation("cos")).is_err());
    }
}
