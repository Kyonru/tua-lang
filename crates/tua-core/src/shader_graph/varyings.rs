//! Cross-stage references use projection indices. Their ranges and the
//! document version travel with the same snapshot as the rest of the graph.
mod link;
mod manage;
use super::ShaderGraph;
pub use link::{can_add_vertex_stage, stage_link, StageChanges, StageLink};
pub use manage::VaryingEdit;

type Edit = (super::ShaderPatch, StageChanges);

pub fn pass_varying(
    source: &str,
    graph: &ShaderGraph,
    from: &str,
    input: &str,
    name: &str,
) -> Result<Edit, String> {
    let edit = link::pass_varying(source, graph, from, input, name)?;
    super::directives::verify(source, &edit.0)?;
    Ok(edit)
}

pub fn add_vertex_stage(source: &str, graph: &ShaderGraph) -> Result<Edit, String> {
    let edit = link::add_vertex_stage(source, graph)?;
    super::directives::verify(source, &edit.0)?;
    Ok(edit)
}

pub fn manage_varying(
    source: &str,
    graph: &ShaderGraph,
    edit: &VaryingEdit,
) -> Result<Edit, String> {
    let edit = manage::manage_varying(source, graph, edit)?;
    super::directives::verify(source, &edit.0)?;
    Ok(edit)
}
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Default, Serialize)]
pub struct Varying {
    pub name: String,
    pub types: BTreeSet<String>,
    pub declarations: Vec<usize>,
    pub writes: Vec<usize>,
    pub reads: Vec<usize>,
    pub unresolved: Vec<usize>,
    pub engine: bool,
    pub conditional: bool,
    /// A single direct assignment from a proven vertex producer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub route: Option<(usize, &'static str)>,
    /// Exact RHS expression text when `route` is present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
}

const VERTEX: u8 = 1;
const PIXEL: u8 = 2;

// Supply only the exact lexical reads of a unique, authored varying.
// Names shadowed in either entry are already excluded by the inspector.
pub(super) fn read_types(source: &str, graph: &ShaderGraph) -> BTreeMap<usize, &'static str> {
    let mut types = BTreeMap::new();
    if source.contains("varying") {
        for row in varyings(source, graph) {
            // Declared once, or once in each stage block with one type.
            let blocks: BTreeSet<_> = row
                .declarations
                .iter()
                .map(|&i| declared_in(source, graph, i))
                .collect();
            if row.engine
                || row.conditional
                || row.types.len() != 1
                || row.declarations.is_empty()
                || row.declarations.len() > 1
                    && (blocks.len() < row.declarations.len() || blocks.contains(&None))
            {
                continue;
            }
            if let Some(ty) = row.types.first().and_then(|t| super::sockets::ty(t)) {
                for read in row.reads {
                    types.insert(read, ty);
                }
            }
        }
    }
    types
}

fn declared_in<'a>(source: &'a str, graph: &ShaderGraph, mut node: usize) -> Option<&'a str> {
    while graph.nodes[node].kind != "declaration" {
        node = graph.nodes[node].parent?;
    }
    super::wires::block(&graph.nodes, source, node)
}

pub fn varyings(source: &str, graph: &ShaderGraph) -> Vec<Varying> {
    let nodes = &graph.nodes;
    let text = |i: usize| &source[nodes[i].bytes.clone()];
    let mut children = vec![vec![]; nodes.len()];
    let mut owners = vec![None; nodes.len()];
    let mut conditional = vec![false; nodes.len()];
    let mut scopes = vec![None; nodes.len()];
    let mut rows = BTreeMap::<&str, Varying>::new();
    let mut functions = BTreeMap::<&str, Vec<usize>>::new();
    let mut references = BTreeMap::<&str, Vec<usize>>::new();
    let mut shadows = BTreeMap::new();
    let mut stages = vec![0u8; nodes.len()];
    let mut queue = VecDeque::new();
    for (i, n) in nodes.iter().enumerate() {
        if let Some(p) = n.parent {
            if n.kind != "comment" {
                children[p].push(i);
            }
            owners[i] = owners[p];
            scopes[i] = scopes[p];
            conditional[i] = conditional[p]
                || nodes[p].kind.starts_with("preproc_") && !graph.stages.contains(&p);
        }
        if n.kind == "function_definition" {
            owners[i] = Some(i);
        }
        if matches!(
            n.kind,
            "function_definition" | "compound_statement" | "for_statement"
        ) {
            scopes[i] = Some(i);
        }
    }
    for (i, n) in nodes.iter().enumerate() {
        if n.kind != "identifier" {
            continue;
        }
        let Some(parent) = n.parent else {
            continue;
        };
        let name = text(i);
        match nodes[parent].kind {
            "function_declarator" => {
                if let Some(owner) = owners[i] {
                    functions.entry(name).or_default().push(owner);
                    stages[owner] = match name {
                        "position" => VERTEX,
                        "effect" => PIXEL,
                        _ => 0,
                    };
                    if stages[owner] != 0 {
                        queue.push_back(owner);
                    }
                }
            }
            "declarator" | "parameter_declaration"
                if children[parent]
                    .iter()
                    .find(|&&c| nodes[c].kind == "identifier")
                    == Some(&i) =>
            {
                if let Some(scope) = scopes[i] {
                    shadows.entry((scope, name)).or_insert(i);
                    continue;
                }
                let Some(list) = nodes[parent].parent else {
                    continue;
                };
                if nodes[list].kind != "declarator_list" {
                    continue;
                }
                let Some(&first) = children[list].first() else {
                    continue;
                };
                let Some(&ty) = children[first].first() else {
                    continue;
                };
                let Some(&spec) = children[ty]
                    .iter()
                    .find(|&&j| nodes[j].kind == "type_specifier")
                else {
                    continue;
                };
                if !(ty + 1..spec)
                    .any(|j| nodes[j].kind == "storage_qualifier" && text(j) == "varying")
                {
                    continue;
                }
                let row = rows.entry(name).or_default();
                row.name = name.into();
                let mut label = text(spec).to_owned();
                for &child in &children[parent] {
                    if nodes[child].kind == "array_specifier" {
                        label.push_str(text(child));
                    }
                }
                row.types.insert(label);
                row.declarations.push(i);
                row.conditional |= conditional[i];
            }
            "function_call" => {
                if let Some(owner) = owners[i] {
                    references.entry(name).or_default().push(owner);
                }
            }
            _ => {}
        }
    }
    // Propagate stage reachability through helpers, including recursive or
    // multiply-referenced calls. Never choose between overloads by spelling.
    let mut calls = vec![vec![]; nodes.len()];
    for (name, callers) in references {
        if let Some([target]) = functions.get(name).map(Vec::as_slice) {
            for caller in callers {
                calls[caller].push(*target);
            }
        }
    }
    while let Some(i) = queue.pop_front() {
        for &callee in &calls[i] {
            if stages[callee] | stages[i] != stages[callee] {
                stages[callee] |= stages[i];
                queue.push_back(callee);
            }
        }
    }
    for name in ["VaryingTexCoord", "VaryingColor"] {
        let row = rows.entry(name).or_default();
        row.name = name.into();
        row.types.insert("vec4".into());
        row.engine = true;
    }
    for (i, n) in nodes.iter().enumerate() {
        let Some(owner) = owners[i] else {
            continue;
        };
        if n.kind != "identifier" {
            continue;
        }
        let Some(row) = rows.get_mut(text(i)) else {
            continue;
        };
        let mut scope = scopes[i];
        let mut hidden = false;
        while let Some(k) = scope {
            if shadows.get(&(k, text(i))).is_some_and(|&start| start <= i) {
                hidden = true;
                break;
            }
            scope = nodes[k].parent.and_then(|p| scopes[p]);
        }
        if hidden {
            continue;
        }
        let mut value = i;
        while let Some(p) = nodes[value].parent.filter(|&p| {
            matches!(
                nodes[p].kind,
                "field_expression" | "subscript_expression" | "parenthesized_expression"
            ) && children[p].first() == Some(&value)
        }) {
            value = p;
        }
        let Some(p) = nodes[value].parent else {
            continue;
        };
        if matches!(
            nodes[p].kind,
            "function_declarator" | "function_call" | "parameter_declaration"
        ) || nodes[p].kind.starts_with("preproc_")
        {
            continue;
        }
        row.conditional |= conditional[i];
        let write = nodes[p].kind == "assignment_expression" && children[p].first() == Some(&value);
        match (stages[owner], write) {
            (VERTEX, true) => row.writes.push(i),
            (PIXEL, false) => row.reads.push(i),
            _ => row.unresolved.push(i),
        }
    }
    // Position components are proven stage-link sources, but a multi-component
    // read such as `pos.xy` has no canvas flow. Match the offered expression.
    let mut offered = None;
    for row in rows.values_mut() {
        if row.engine
            || row.conditional
            || row.declarations.len() != 1
            || !row.unresolved.is_empty()
        {
            continue;
        }
        let [write] = row.writes.as_slice() else {
            continue;
        };
        let Some(assign) = nodes[*write]
            .parent
            .filter(|&p| nodes[p].kind == "assignment_expression")
        else {
            continue;
        };
        let [_, op, value] = children[assign].as_slice() else {
            continue;
        };
        let Some(s) = nodes[*value].socket else {
            continue;
        };
        if text(*op) == "="
            && s.stage == "vertex"
            && row.types.contains(s.ty)
            && nodes[s.block].parent == Some(s.owner)
            && nodes[assign]
                .parent
                .is_some_and(|p| nodes[p].kind == "expression_statement")
        {
            row.route = s.flow.or_else(|| {
                let offered = offered.get_or_insert_with(|| link::analyze(source, graph).ok());
                let value = text(*value);
                offered
                    .as_ref()?
                    .sources
                    .iter()
                    .find(|v| v.expression == value && row.types.contains(v.ty))
                    .and_then(|v| Some((v.node?, v.channel)))
            });
            if row.route.is_some() {
                row.expression = Some(text(*value).to_owned());
            }
        }
    }
    rows.into_values()
        .filter(|r| {
            !r.engine
                || !r.declarations.is_empty()
                || !r.writes.is_empty()
                || !r.reads.is_empty()
                || !r.unresolved.is_empty()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_graph::shader_graph;

    #[test]
    fn scopes_helpers_components_and_engine_values() {
        let src = "varying highp vec2 flow, spare; vec2 readFlow() {return flow;} vec4 position(mat4 m,vec4 p){flow.x=p.x; flow.y=p.y; return m*p;} vec4 effect(vec4 c,Image t,vec2 uv,vec2 s){{vec2 flow=uv; c.xy=flow;}return vec4(readFlow(),flow.x,VaryingColor.a);}";
        let g = shader_graph(src, None).unwrap();
        let rows = varyings(src, &g);
        let flow = rows.iter().find(|r| r.name == "flow").unwrap();
        assert_eq!(
            (flow.writes.len(), flow.reads.len(), flow.unresolved.len()),
            (2, 2, 0)
        );
        assert!(flow.types.contains("vec2"));
        assert!(rows
            .iter()
            .any(|r| r.engine && r.name == "VaryingColor" && r.reads.len() == 1));
        assert!(rows
            .iter()
            .any(|r| r.name == "spare" && r.declarations.len() == 1));
        for &index in flow
            .declarations
            .iter()
            .chain(&flow.writes)
            .chain(&flow.reads)
        {
            assert_eq!(&src[g.nodes[index].bytes.clone()], "flow");
        }
    }

    #[test]
    fn conditional_declarations_are_not_merged_into_a_certain_type() {
        let src = "#ifdef A\nvarying vec2 v;\n#else\nvarying float v;\n#endif\n#ifdef PIXEL\nvec4 effect(vec4 c,Image i,vec2 u,vec2 s){return vec4(v);}\n#endif";
        let rows = varyings(src, &shader_graph(src, None).unwrap());
        assert!(rows[0].conditional);
        assert_eq!(rows[0].types.len(), 2);
        assert_eq!(rows[0].declarations.len(), 2);
        assert_eq!(rows[0].reads.len(), 1);
    }
}
