//! Plan every destination against the same source, then verify all bindings
//! again after applying the combined patch to a private copy.
use super::{chain, edit_graph, GraphNode, ShaderGraph, ShaderGraphProject, ShaderPatch};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transfer {
    output: String,
    from: String,
    channel: String,
    inputs: Vec<String>,
}

fn bound(graph: &ShaderGraph, input: &GraphNode, owner: &str, channel: &str) -> bool {
    let endpoint = input
        .socket
        .and_then(|s| s.flow)
        .or_else(|| input.uniform_source.map(|i| (i, "out")));
    endpoint.is_some_and(|(i, port)| graph.nodes[i].id == owner && port == channel)
}

pub fn transfer_consumers(
    source: &str,
    owner: &str,
    request: &Transfer,
    project: Option<&ShaderGraphProject<'_>>,
) -> Result<ShaderPatch, String> {
    if !(1..=64).contains(&request.inputs.len()) {
        return Err("Choose 1 to 64 inputs.".into());
    }
    if owner == request.from && request.output == request.channel {
        return Err("Choose a different output.".into());
    }
    let graph = edit_graph(source, project)?;
    let mut edits = vec![];
    for (index, id) in request.inputs.iter().enumerate() {
        let name = format!("Input {}", index + 1);
        let input = graph
            .nodes
            .iter()
            .find(|n| n.id == *id)
            .ok_or_else(|| format!("{name} has changed."))?;
        let line = source[..input.bytes.start]
            .bytes()
            .filter(|&b| b == b'\n')
            .count()
            + 1;
        let name = format!("{name} on line {line}");
        if !bound(&graph, input, owner, &request.output) || request.inputs[..index].contains(id) {
            return Err(format!(
                "{name} no longer has the expected connection or was selected twice."
            ));
        }
        let old = &source[input.bytes.clone()];
        if old.contains("/*") || old.contains("//") {
            return Err(format!("{name} contains a comment. Edit it in source."));
        }
        let value = chain::reference(source, &graph, input, &request.from, &request.channel)
            .map_err(|reason| format!("{name} — {reason}"))?;
        edits.push((input, value, name));
    }
    edits.sort_by_key(|(n, _, _)| n.bytes.start);
    let start = edits[0].0.bytes.start;
    let mut end = start;
    let mut new_text = String::new();
    for (input, value, name) in &edits {
        if input.bytes.start < end {
            return Err(format!("{name} overlaps another input."));
        }
        new_text.push_str(&source[end..input.bytes.start]);
        new_text.push_str(value);
        end = input.bytes.end;
    }
    let bytes = start..end;
    let mut proposed = source.to_owned();
    proposed.replace_range(bytes.clone(), &new_text);
    let next = edit_graph(&proposed, project)?;
    for (input, _, name) in &edits {
        if next.incomplete
            || next.truncated
            || !next
                .nodes
                .iter()
                .any(|n| n.id == input.id && bound(&next, n, &request.from, &request.channel))
        {
            return Err(format!("{name} would no longer read the selected output."));
        }
    }
    let preserve_slots = graph.nodes.len() == next.nodes.len()
        && graph
            .nodes
            .iter()
            .zip(&next.nodes)
            .all(|(a, b)| a.kind == b.kind && a.id == b.id);
    let patch = ShaderPatch {
        bytes,
        new_text,
        preserve_slots,
        mapped_nodes: vec![],
        draft_ranges: vec![],
        extracted_ranges: vec![],
    };
    super::directives::verify(source, &patch)?;
    Ok(patch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_graph::shader_graph;

    #[test]
    fn refuses_an_output_from_another_function() {
        let src = "float f(float x){ float y = cos(x); return y; } vec4 effect(vec4 tint, Image img, vec2 uv, vec2 px) { float a = sin(uv.x); return vec4(a, a, a, 1.0); }";
        let graph = shader_graph(src, None).unwrap();
        let id = |text: &str| {
            graph
                .nodes
                .iter()
                .find(|n| &src[n.bytes.clone()] == text)
                .unwrap()
                .id
                .clone()
        };
        let owner = id("sin(uv.x)");
        let inputs = graph
            .nodes
            .iter()
            .filter(|n| bound(&graph, n, &owner, "out"))
            .map(|n| n.id.clone())
            .collect();
        let request = Transfer {
            output: "out".into(),
            from: id("cos(x)"),
            channel: "out".into(),
            inputs,
        };
        let error = transfer_consumers(src, &owner, &request, None)
            .err()
            .unwrap();
        assert!(error.contains("Input 1 on line"), "{error}");
    }

    #[test]
    fn transfer_is_atomic_and_rejects_mismatched_late_and_cyclic_inputs() {
        let src = "vec4 effect(vec4 tint, Image img, vec2 uv, vec2 px) { float a = sin(uv.x); float b = cos(uv.y); float c = a - b; return vec4(a, /* keep */ a, c, 1.0); }";
        let graph = shader_graph(src, None).unwrap();
        let id = |text: &str| {
            graph
                .nodes
                .iter()
                .find(|n| &src[n.bytes.clone()] == text)
                .unwrap()
                .id
                .clone()
        };
        let producer = id("sin(uv.x)");
        let uses: Vec<_> = graph
            .nodes
            .iter()
            .filter(|n| bound(&graph, n, &producer, "out"))
            .map(|n| n.id.clone())
            .collect();
        assert_eq!(uses.len(), 3);
        let mut request = Transfer {
            output: "out".into(),
            from: id("cos(uv.y)"),
            channel: "out".into(),
            inputs: uses[1..].to_vec(),
        };
        let patch = transfer_consumers(src, &producer, &request, None).unwrap();
        let mut edited = src.to_owned();
        edited.replace_range(patch.bytes, &patch.new_text);
        assert_eq!(
            edited,
            src.replace("vec4(a, /* keep */ a", "vec4(b, /* keep */ b")
        );
        for invalid in ["stale".to_owned(), uses[1].clone(), id("uv.y")] {
            request.inputs[1] = invalid;
            assert!(transfer_consumers(src, &producer, &request, None)
                .err()
                .unwrap()
                .contains("Input 2"));
        }
        request.from = id("a - b");
        request.inputs[1] = uses[0].clone();
        assert!(transfer_consumers(src, &producer, &request, None)
            .err()
            .unwrap()
            .contains("Input 2"));
    }
}
