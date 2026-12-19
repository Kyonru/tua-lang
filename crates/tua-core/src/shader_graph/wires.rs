//! A shared value is an ordinary local GLSL constant. Reconstruct its fan-out
//! from the authored statements, including after a reload without a sidecar.
use super::{parse, GraphNode, ShaderGraph, ShaderPatch, MAX_BYTES};
use std::collections::BTreeMap;

#[derive(Clone)]
pub struct Wire {
    pub block: usize,
    pub statement: usize,
    pub scalar: &'static str,
    pub name: Option<String>,
    pub binding: Option<usize>,
}

pub(super) fn scalar(text: &str) -> Option<&'static str> {
    if matches!(text, "true" | "false") {
        return Some("bool");
    }
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    if unsigned.starts_with("0x") || unsigned.starts_with("0X") {
        return None;
    }
    if unsigned.ends_with(['u', 'U']) {
        Some("uint")
    } else if unsigned.ends_with("lf") || unsigned.ends_with("LF") {
        None
    } else if unsigned.contains(['.', 'e', 'E', 'f', 'F']) {
        Some("float")
    } else {
        Some("int")
    }
}

// Only share literal values and pure scalar built-ins of float literals.
// Keep reads, side effects and control flow at their exact authored locations.
pub(super) fn context(nodes: &[GraphNode], index: usize) -> Option<(usize, usize)> {
    let mut current = index;
    while let Some(parent) = nodes[current].parent {
        match nodes[parent].kind {
            "statement_list" => {
                let block = nodes[parent].parent?;
                return (nodes[block].kind == "compound_statement")
                    .then_some((block, nodes[current].bytes.start));
            }
            "statement"
            | "simple_statement"
            | "expression_statement"
            | "return_statement"
            | "local_declaration"
            | "declarator_list"
            | "declarator"
            | "field_expression"
            | "binary_expression"
            | "assignment_expression"
            | "argument_list"
            | "function_call"
            | "parenthesized_expression"
            | "unary_expression"
            | "conditional_expression"
            | "subscript_expression" => current = parent,
            _ => return None,
        }
    }
    None
}

pub(super) fn simple_directives(source: &str) -> bool {
    !source
        .lines()
        .any(|line| line.contains('#') && !line.trim_start().starts_with("#pragma language "))
}

// Recognize only top-level, positive stage guards around one matching
// entry point. Keep every preprocessor node and all original indices.
// Mask just the verified directives to check for any other configuration.
pub(super) fn stage_guards(source: &str, graph: &ShaderGraph) -> bool {
    if graph.incomplete || graph.truncated || !source.contains("#ifdef") {
        return false;
    }
    let mut masked = source.to_owned();
    let mut found = false;
    for (i, n) in graph.nodes.iter().enumerate() {
        if !n.kind.starts_with("preproc_") {
            continue;
        }
        if n.parent.is_some() {
            return false;
        }
        let raw = &source[n.bytes.clone()];
        if raw.trim() == "#pragma language glsl3" || raw.trim() == "#pragma language glsl1" {
            continue;
        }
        if n.kind != "preproc_ifdef" || !raw.ends_with("#endif") {
            return false;
        }
        let Some(head) = raw.lines().next() else {
            return false;
        };
        let expected = match head.trim_end() {
            "#ifdef VERTEX" => "position",
            "#ifdef PIXEL" => "effect",
            _ => return false,
        };
        let mut children = graph.nodes[i + 1..]
            .iter()
            .take_while(|c| c.bytes.start < n.bytes.end)
            .filter(|c| c.parent == Some(i) && c.kind != "comment");
        let (Some(flag), Some(function), None) =
            (children.next(), children.next(), children.next())
        else {
            return false;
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
            return false;
        }
        masked.replace_range(
            n.bytes.start..n.bytes.start + head.len(),
            &" ".repeat(head.len()),
        );
        masked.replace_range(n.bytes.end - 6..n.bytes.end, "      ");
        found = true;
    }
    if !simple_directives(&masked) || source.contains("\\\n") || source.contains("\\\r") {
        return false;
    }
    found
}

/// The top-level `#ifdef VERTEX` and `#ifdef PIXEL` blocks whose functions
/// belong to that stage. Other directives may surround or share the block, but
/// an alternate branch or the other stage's entry makes it ambiguous.
pub(super) fn stages(source: &str, graph: &ShaderGraph) -> Vec<usize> {
    if graph.incomplete || graph.truncated {
        return Vec::new();
    }
    let nodes = &graph.nodes;
    let text = |i: usize| &source[nodes[i].bytes.clone()];
    nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| {
            if n.kind != "preproc_ifdef" || n.parent.is_some() || !text(*i).ends_with("#endif") {
                return false;
            }
            let head = text(*i).lines().next().unwrap_or_default();
            let mut words = head.trim_start_matches(['#', ' ', '\t']).split_whitespace();
            let other = match (words.next(), words.next(), words.next()) {
                (Some("ifdef"), Some(stage), rest)
                    if rest.is_none_or(|w| w.starts_with("//") || w.starts_with("/*")) =>
                {
                    match stage {
                        "VERTEX" => "effect",
                        "PIXEL" => "position",
                        _ => return false,
                    }
                }
                _ => return false,
            };
            !nodes.iter().enumerate().any(|(j, child)| {
                child.parent == Some(*i)
                    && (child.kind.starts_with("preproc_el")
                        || entry(source, graph, j) == Some(other))
            })
        })
        .map(|(i, _)| i)
        .collect()
}

/// The declared name of a function definition, recognized or not.
pub(super) fn entry<'a>(source: &'a str, graph: &ShaderGraph, function: usize) -> Option<&'a str> {
    let child = |parent: usize, kind: &str| {
        graph.nodes[parent + 1..]
            .iter()
            .take_while(|n| n.bytes.start < graph.nodes[parent].bytes.end)
            .position(|n| n.parent == Some(parent) && n.kind == kind)
            .map(|i| parent + 1 + i)
    };
    if graph.nodes[function].kind != "function_definition" {
        return None;
    }
    let name = child(child(function, "function_declarator")?, "identifier")?;
    Some(&source[graph.nodes[name].bytes.clone()])
}

pub(super) fn annotate(nodes: &mut [GraphNode], children: &[Vec<usize>], source: &str) {
    let mut constants = BTreeMap::new();
    for index in 0..nodes.len() {
        let node = &nodes[index];
        let constant_call = node.builtin.as_ref().is_some_and(|b| b.scalar_math)
            && children[children[index][1]].iter().all(|&arg| {
                nodes[arg].numeric && scalar(&source[nodes[arg].bytes.clone()]) == Some("float")
            });
        if !(constant_call
            || node.numeric
            || node.kind == "bool_literal"
            || node.expression_input && node.kind == "identifier")
        {
            continue;
        }
        let Some((block, statement)) = context(nodes, index) else {
            continue;
        };
        let text = &source[node.bytes.clone()];
        let wire = if constant_call || node.numeric || node.kind == "bool_literal" {
            let Some(scalar) = (if constant_call {
                Some("float")
            } else {
                scalar(text)
            }) else {
                continue;
            };
            let mut name = None;
            if node.parent.is_some_and(|p| nodes[p].kind == "declarator") {
                let prefix = &source[statement..node.bytes.start];
                if let Some(start) = prefix.trim_end().strip_suffix('=') {
                    let mut words = start.split_whitespace();
                    if let (Some("const"), Some(ty), Some(symbol), None) =
                        (words.next(), words.next(), words.next(), words.next())
                    {
                        if ty == scalar
                            && symbol
                                .bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                        {
                            constants.insert((block, symbol), index);
                            name = Some(symbol.to_owned());
                        }
                    }
                }
            }
            if name.is_none() && !node.expression_input {
                continue;
            }
            Wire {
                block,
                statement,
                scalar,
                name,
                binding: None,
            }
        } else {
            let Some(&binding) = constants.get(&(block, text)) else {
                continue;
            };
            let Some(decl) = nodes[binding].wire.as_ref() else {
                continue;
            };
            if decl.statement >= statement {
                continue;
            }
            Wire {
                block,
                statement,
                scalar: decl.scalar,
                name: None,
                binding: Some(binding),
            }
        };
        nodes[index].wire = Some(wire);
    }
}

pub(super) fn link(
    source: &str,
    graph: &ShaderGraph,
    target: &GraphNode,
    from: &str,
) -> Result<ShaderPatch, &'static str> {
    let (index, output) = graph
        .nodes
        .iter()
        .enumerate()
        .find(|(_, node)| {
            node.id == from
                && (node.uniform.is_some()
                    || node.builtin.is_some()
                    || node.numeric
                    || node.kind == "bool_literal")
        })
        .ok_or("Select a scalar value output.")?;
    if let Some(uniform) = &output.uniform {
        if uniform.connectable
            && target.numeric
            && target.expression_input
            && target
                .operand
                .is_some_and(|op| index < op.function && !uniform.shadowed.contains(&op.function))
            && target.wire.as_ref().is_some_and(|w| w.scalar == "float")
        {
            return checked_patch(source, target.bytes.clone(), uniform.name.clone());
        }
        return Err("Choose a float literal where this uniform is in scope.");
    }
    let (Some(a), Some(b)) = (&output.wire, &target.wire) else {
        return Err("Edit this expression in source.");
    };
    if !target.expression_input
        || target.builtin.is_some()
        || output.bytes.contains(&target.bytes.start)
        || target.bytes.contains(&output.bytes.start)
        || b.binding == Some(index)
        || a.block != b.block
        || a.scalar != b.scalar
    {
        return Err("Choose a different input of the same scalar type in this block.");
    }
    if let Some(name) = &a.name {
        if a.statement >= b.statement {
            return Err("The constant must be declared before this input.");
        }
        return checked_patch(source, target.bytes.clone(), name.clone());
    }
    promote(source, output, Some(target))
}

pub(super) fn promote(
    source: &str,
    output: &GraphNode,
    target: Option<&GraphNode>,
) -> Result<ShaderPatch, &'static str> {
    let a = output
        .wire
        .as_ref()
        .filter(|w| w.name.is_none() && w.binding.is_none() && output.expression_input)
        .ok_or("Choose a scalar literal in a simple statement.")?;
    let mut start = a.statement;
    let mut end = output.bytes.end;
    let mut spans = vec![output.bytes.clone()];
    if let Some(other) = target {
        let b = other.wire.as_ref().ok_or("Select a scalar input.")?;
        start = start.min(b.statement);
        end = end.max(other.bytes.end);
        spans.push(other.bytes.clone());
    }
    let names: std::collections::BTreeSet<_> = source
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .collect();
    let name = (1..)
        .map(|n| format!("tuaValue{n}"))
        .find(|name| !names.contains(name.as_str()))
        .unwrap();
    let indent = source[..start].rsplit('\n').next().unwrap_or_default();
    let separator = if indent.trim().is_empty() {
        format!(
            "{}{indent}",
            if source.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            }
        )
    } else {
        " ".to_owned()
    };
    let mut body = source[start..end].to_owned();
    spans.sort_by_key(|span| std::cmp::Reverse(span.start));
    for span in spans {
        body.replace_range(span.start - start..span.end - start, &name);
    }
    let new_text = format!(
        "const {} {name} = {};{separator}{body}",
        a.scalar,
        &source[output.bytes.clone()]
    );
    checked_patch(source, start..end, new_text)
}

pub(super) fn checked_patch(
    source: &str,
    bytes: std::ops::Range<usize>,
    new_text: String,
) -> Result<ShaderPatch, &'static str> {
    if source.len() - bytes.len() + new_text.len() > MAX_BYTES {
        return Err("Edited shader exceeds the graph size limit.");
    }
    let mut check = source.to_owned();
    check.replace_range(bytes.clone(), &new_text);
    if parse(&check)?.root_node().has_error() {
        return Err("This connection requires a source edit.");
    }
    Ok(ShaderPatch {
        bytes,
        new_text,
        draft_ranges: Vec::new(),
        extracted_ranges: Vec::new(),
        mapped_nodes: Vec::new(),
        preserve_slots: false,
    })
}

pub(super) fn unlink(
    source: &str,
    graph: &ShaderGraph,
    node: &GraphNode,
) -> Result<ShaderPatch, &'static str> {
    let index = node
        .wire
        .as_ref()
        .and_then(|wire| wire.binding)
        .ok_or("Choose a connected scalar input.")?;
    let value = &source[graph.nodes[index].bytes.clone()];
    let replacement = if value.starts_with('-') {
        format!("({value})")
    } else {
        value.to_owned()
    };
    checked_patch(source, node.bytes.clone(), replacement)
}

#[cfg(test)]
mod tests {
    use crate::shader_graph::{shader_graph, shader_graph_edit, GraphAction};

    fn link(source: &str, a: &str, b: &str) -> Result<String, &'static str> {
        let graph = shader_graph(source, None)?;
        let find = |text: &str| {
            graph
                .nodes
                .iter()
                .find(|n| n.kind != "argument_list" && &source[n.bytes.clone()] == text)
                .unwrap()
        };
        let patch = shader_graph_edit(source, &find(b).id, GraphAction::Link(&find(a).id), None)?;
        let mut result = source.to_owned();
        result.replace_range(patch.bytes, &patch.new_text);
        Ok(result)
    }

    #[test]
    fn wires_round_trip_through_glsl() {
        let wave = include_str!("../../../../examples/features/src/assets/wave.glsl")
            .replace('\n', "\r\n");
        let connected = link(&wave, "20.0", "0.01").unwrap();
        assert_eq!(
            connected,
            wave.replace(
                "    uv.x +=",
                "    const float tuaValue1 = 20.0;\r\n    uv.x +="
            )
            .replace("uv.y * 20.0", "uv.y * tuaValue1")
            .replace("* 0.01", "* tuaValue1")
        );
        let graph = shader_graph(&connected, None).unwrap();
        let refs: Vec<_> = graph
            .nodes
            .iter()
            .filter(|n| n.wire.as_ref().is_some_and(|w| w.binding.is_some()))
            .collect();
        assert_eq!(refs.len(), 2);
        let patch = shader_graph_edit(&connected, &refs[1].id, GraphAction::Unlink, None).unwrap();
        assert_eq!(patch.new_text, "20.0");
        assert_eq!(&connected[patch.bytes], "tuaValue1");
        let changed = link(&connected.replace(" + time", " + 3.0"), "20.0", "3.0").unwrap();
        assert!(changed.contains("tuaValue1 + tuaValue1"));
    }

    #[test]
    fn signed_and_boolean_values_keep_their_declared_type() {
        let source = "void f(){x *= 2.0; y *= 3.0;}";
        let result = link(source, "2.0", "3.0").unwrap();
        let graph = shader_graph(&result, None).unwrap();
        let value = graph.nodes.iter().find(|node| node.numeric).unwrap();
        assert!(shader_graph_edit(&result, &value.id, GraphAction::Replace("4"), None).is_err());
        let edit =
            shader_graph_edit(&result, &value.id, GraphAction::Replace("-0.5"), None).unwrap();
        let mut changed = result;
        changed.replace_range(edit.bytes, &edit.new_text);
        let graph = shader_graph(&changed, None).unwrap();
        assert_eq!(
            graph
                .nodes
                .iter()
                .filter(|node| node.wire.as_ref().is_some_and(|w| w.binding.is_some()))
                .count(),
            2
        );
        let booleans = link("void f(){x = true; y = false;}", "true", "false").unwrap();
        assert!(booleans.contains("const bool tuaValue1 = true;"));
    }

    #[test]
    fn compact_ports_only_share_proven_inputs() {
        let src = "extern number time; void f(){x = sin(0.5) + 2.0;}";
        let wired = link(src, "extern number time;", "0.5").unwrap();
        assert_eq!(wired, src.replace("0.5", "time"));
        let model = shader_graph(&wired, None).unwrap();
        assert!(model
            .nodes
            .iter()
            .any(|node| node.uniform_source == Some(0)));
        assert!(link(&wired, "sin(time)", "2.0").is_err());
        assert!(link(src, "sin(0.5)", "0.5").is_err());
        let fanout = link(src, "sin(0.5)", "2.0").unwrap();
        assert!(fanout.contains("const float tuaValue1 = sin(0.5); x = tuaValue1 + tuaValue1;"));
        let graph = shader_graph(&fanout, None).unwrap();
        assert_eq!(
            graph
                .nodes
                .iter()
                .filter(|n| n.wire.as_ref().is_some_and(|w| w.binding.is_some()))
                .count(),
            2
        );
        for invalid in [
            "extern number time; void f(float time){x = sin(0.5);}",
            "extern number time; void f(){float time; x = sin(0.5);}",
            "extern number time; void f(){const float x = sin(0.5);}",
            "void f(){x = sin(0.5);} extern number time;",
        ] {
            assert!(link(invalid, "extern number time;", "0.5").is_err());
        }
    }

    #[test]
    fn wires_respect_blocks_types_and_directives() {
        assert!(link("void f(){x *= 2.0; {y *= 3.0;}}", "2.0", "3.0").is_err());
        assert!(link("void f(){x *= 2.0; y *= 3;}", "2.0", "3").is_err());
        assert!(link("#define X 1\nvoid f(){x *= 2.0; y *= 3.0;}", "2.0", "3.0").is_err());
        let result = link(
            "void f(){float tuaValue1; x *= 2.0; /* keep */ y *= 3.0;}",
            "3.0",
            "2.0",
        )
        .unwrap();
        assert!(result
            .contains("const float tuaValue2 = 3.0; x *= tuaValue2; /* keep */ y *= tuaValue2;"));
    }
}
