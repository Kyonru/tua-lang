//! Export only expressions that round-trip through the existing operation catalog.
//! Never serialize arbitrary GLSL, paths or executable templates to the clipboard.
use super::{operations, GraphNode, ShaderGraph};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub struct FragmentNode {
    id: String,
    operation: &'static str,
    values: BTreeMap<String, String>,
    links: BTreeMap<String, Link>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Link {
    Internal {
        from: String,
        output: &'static str,
    },
    External {
        uniform: String,
        output: &'static str,
    },
    Missing {
        missing: String,
        output: &'static str,
    },
}

const UNSUPPORTED: &str = "This selection includes a source block without an equivalent draft. Select typed operations or copy GLSL.";

pub fn fragment(
    graph: &ShaderGraph,
    source: &str,
    ids: &[String],
) -> Result<Vec<FragmentNode>, &'static str> {
    let selected: BTreeSet<_> = ids.iter().collect();
    if ids.is_empty()
        || ids.len() > 64
        || selected.len() != ids.len()
        || graph.incomplete
        || graph.truncated
    {
        return Err("Select 1 to 64 unique operations in a complete shader.");
    }
    let nodes = &graph.nodes;
    let mut children = vec![vec![]; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        if let Some(p) = n.parent.filter(|_| n.kind != "comment") {
            children[p].push(i);
        }
    }
    let text = |n: &GraphNode| &source[n.bytes.clone()];
    let mut result = Vec::new();
    for (i, n) in nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| selected.contains(&n.id))
    {
        let socket = n.socket.ok_or(UNSUPPORTED)?;
        let mut args = children[i].as_slice();
        let key = if n.numeric && socket.ty == "float" {
            "float".to_owned()
        } else if n.kind == "binary_expression" {
            let op = match n.operator.as_deref() {
                Some("+") => "add",
                Some("-") => "subtract",
                Some("*") => "multiply",
                Some("/") => "divide",
                _ => return Err(UNSUPPORTED),
            };
            if socket.ty == "float" {
                op.into()
            } else if let Some(size) = socket.ty.strip_prefix("vec") {
                let scalar = args
                    .last()
                    .is_some_and(|&a| nodes[a].socket.is_some_and(|s| s.ty == "float"));
                let op = if scalar && op == "multiply" {
                    "scale"
                } else {
                    op
                };
                format!("{op}Vec{size}")
            } else {
                return Err(UNSUPPORTED);
            }
        } else if n.builtin.is_some() {
            let [callee, list] = args else {
                return Err(UNSUPPORTED);
            };
            args = &children[*list];
            match text(&nodes[*callee]) {
                "vec2" => "combine2",
                "vec3" => "combine3",
                "vec4" => "combine4",
                "mix" if socket.ty == "vec4" => "lerpVec4",
                "atan" if args.len() == 2 => "atan2",
                "sin" | "cos" | "pow" | "clamp" | "mix" | "step" | "smoothstep" | "tan" | "abs"
                | "asin" | "acos" | "atan" | "radians" | "degrees" | "fract" | "floor" | "ceil"
                | "sign" | "min" | "max" | "sqrt" | "exp" => text(&nodes[*callee]),
                "length" => "lengthVec2",
                "normalize" => "normalizeVec2",
                "distance" => "distanceVec2",
                "dot" => "dotVec2",
                "cross" => "crossVec3",
                "Texel" => "sampleTexture",
                _ => return Err(UNSUPPORTED),
            }
            .to_owned()
        } else if n.kind == "identifier" && socket.binding.is_none() {
            let f = nodes[socket.owner].function.as_ref().ok_or(UNSUPPORTED)?;
            let index = f
                .inputs
                .iter()
                .position(|s| s == text(n))
                .ok_or(UNSUPPORTED)?;
            match (socket.stage, index) {
                ("pixel", 0) => "vertexColor",
                ("pixel", 1) => "sprite",
                ("pixel", 2) => "textureCoords",
                ("pixel", 3) => "screenCoords",
                ("vertex", 0) => "transformMatrix",
                ("vertex", 1) => "vertexPosition",
                _ => return Err(UNSUPPORTED),
            }
            .to_owned()
        } else {
            return Err(UNSUPPORTED);
        };
        let op = operations()
            .iter()
            .find(|op| {
                op.id == key
                    && op.outputs.len() == 1
                    && op.outputs[0].ty == socket.ty
                    && (n.numeric || op.inputs.len() == args.len())
            })
            .ok_or(UNSUPPORTED)?;
        let mut card = FragmentNode {
            id: n.id.clone(),
            operation: op.id,
            values: BTreeMap::new(),
            links: BTreeMap::new(),
        };
        if n.numeric {
            card.values.insert("value".into(), text(n).into());
        }
        for (port, &arg) in op.inputs.iter().zip(args) {
            // Compact projection hides single-child parentheses. Preserve the
            // wire to the visible operation on the other side of that wrapper.
            let mut index = arg;
            while nodes[index].kind == "parenthesized_expression" && children[index].len() == 1 {
                index = children[index][0];
            }
            let input = &nodes[index];
            let s = input
                .socket
                .filter(|s| s.ty == port.ty)
                .ok_or(UNSUPPORTED)?;
            let link = if selected.contains(&input.id) {
                Link::Internal {
                    from: input.id.clone(),
                    output: "out",
                }
            } else if input.numeric && s.ty == "float" {
                card.values.insert(port.id.clone(), text(input).into());
                continue;
            } else if let Some(u) = input
                .uniform_source
                .and_then(|idx| nodes[idx].uniform.as_ref())
            {
                Link::External {
                    uniform: u.name.clone(),
                    output: "out",
                }
            } else if let Some(producer) = s
                .binding
                .map(|idx| &nodes[idx])
                .filter(|p| selected.contains(&p.id))
            {
                if nodes.iter().any(|other| {
                    other.kind == "identifier"
                        && other.bytes.start >= producer.bytes.end
                        && other.bytes.start < input.bytes.start
                        && text(other) == text(input)
                        && !other
                            .socket
                            .is_some_and(|read| read.input && read.binding == s.binding)
                }) {
                    return Err("The selected local may have changed before its use.");
                }
                Link::Internal {
                    from: producer.id.clone(),
                    output: "out",
                }
            } else {
                Link::Missing {
                    missing: if input.kind == "identifier" {
                        text(input).into()
                    } else {
                        port.id.clone()
                    },
                    output: "out",
                }
            };
            card.links.insert(port.id.clone(), link);
        }
        result.push(card);
    }
    if result.len() != ids.len() {
        return Err("The selection changed.");
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_graph::shader_graph;
    #[test]
    fn fragment_preserves_internal_edges_literals_and_external_identity() {
        let source =
            "extern number time; float f(float phase) {return mix((sin(phase)),cos(time),0.4);}";
        let graph = shader_graph(source, None).unwrap();
        let ids: Vec<_> = graph
            .nodes
            .iter()
            .filter(|n| n.builtin.is_some())
            .map(|n| n.id.clone())
            .collect();
        let cards = fragment(&graph, source, &ids).unwrap();
        assert_eq!(cards.len(), 3);
        assert_eq!(cards[0].values["t"], "0.4");
        assert!(matches!(&cards[0].links["a"],Link::Internal{from,..} if from==&ids[1]));
        assert!(matches!(&cards[1].links["angle"], Link::Missing{missing,..} if missing=="phase"));
        assert!(matches!(&cards[2].links["angle"], Link::External{uniform,..} if uniform=="time"));
        assert!(fragment(&graph, source, &[ids[0].clone(), ids[0].clone()]).is_err());
        assert!(fragment(&graph, source, &[graph.nodes[0].id.clone()]).is_err());
    }
}
