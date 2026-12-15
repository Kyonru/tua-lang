//! Resolve a bounded DAG against one snapshot, then return a single text patch.
use super::{
    catalog::Operation, operations, sockets, wires, GraphNode, ShaderGraph, ShaderPatch, Socket,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, &'static str>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chain {
    root: Endpoint,
    nodes: Vec<Draft>,
    #[serde(default)]
    bridge: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Endpoint {
    from: String,
    output: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    id: String,
    operation: String,
    #[serde(default)]
    values: BTreeMap<String, String>,
    #[serde(default)]
    links: BTreeMap<String, Endpoint>,
}

struct Planner<'a> {
    source: &'a str,
    graph: &'a ShaderGraph,
    target: &'a GraphNode,
    socket: Socket,
    names: BTreeSet<String>,
    statements: BTreeMap<usize, Vec<String>>,
    replacements: BTreeMap<usize, (usize, String)>,
    cache: BTreeMap<String, String>,
    visiting: BTreeSet<String>,
    uses: BTreeMap<String, usize>,
}

fn literal(value: &str) -> Result<String> {
    if value.len() > 120
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || b".eE+-".contains(&b))
        || value.starts_with('+')
        || !value.contains(['.', 'e', 'E'])
        || !value.parse::<f32>().is_ok_and(f32::is_finite)
    {
        return Err("Enter one finite float for each component.");
    }
    Ok(value.to_owned())
}

fn channel(ty: &str, output: &str) -> Result<&'static str> {
    if output == "out" {
        return sockets::ty(ty).ok_or("Unknown output type.");
    }
    match (ty, output) {
        ("vec2", "xy" | "yx") => Ok("vec2"),
        ("vec2" | "vec3" | "vec4", "x" | "y")
        | ("vec3" | "vec4", "z" | "r" | "g" | "b")
        | ("vec4", "a" | "w") => Ok("float"),
        _ => Err("Choose an available output channel."),
    }
}

fn statement_safe(graph: &ShaderGraph, source: &str, start: usize) -> bool {
    let Some(stmt) = graph.nodes.iter().find(|n| {
        n.bytes.start == start
            && matches!(
                n.kind,
                "local_declaration" | "return_statement" | "expression_statement"
            )
    }) else {
        return false;
    };
    let text = &source[stmt.bytes.clone()];
    !text.contains("++")
        && !text.contains("--")
        && !text.contains('?')
        && !text.contains("&&")
        && !text.contains("||")
        && !graph.nodes.iter().any(|n| {
            stmt.bytes.contains(&n.bytes.start)
                && ((n.kind == "function_call" && n.builtin.is_none())
                    || n.kind == "assignment_expression" && n.bytes.start != start)
        })
}

impl Planner<'_> {
    fn temporary(&mut self, start: usize, ty: &str, value: &str) -> Result<String> {
        // connect already proved the destination statement, including the
        // checked helper-input case. Hoisting at a different source site
        // requires its own proof. Never hoist out of short-circuit operands.
        if ty == "Image"
            || (start != self.socket.statement && !statement_safe(self.graph, self.source, start))
        {
            return Err("Sharing would move an evaluation across a side effect or branch.");
        }
        let name = (1..)
            .map(|i| format!("tuaWire{i}"))
            .find(|n| self.names.insert(n.clone()))
            .unwrap();
        self.statements
            .entry(start)
            .or_default()
            .push(format!("{ty} {name} = {value};"));
        Ok(name)
    }

    fn supplied_value(&self, op: &Operation, output: &str) -> Result<(&'static str, String)> {
        let input = op.love.ok_or("Unknown LÖVE input.")?;
        let port = op
            .outputs
            .iter()
            .find(|p| p.id == output)
            .ok_or("Unknown LÖVE output.")?;
        if op.stage != "any" && op.stage != self.socket.stage {
            return Err("This operation is unavailable in this shader stage.");
        }
        if self.graph.nodes.iter().any(|node| {
            node.kind == "identifier"
                && input.matches(&self.source[node.bytes.clone()])
                && node.parent.is_some_and(|p| {
                    matches!(
                        self.graph.nodes[p].kind,
                        "parameter_declaration" | "function_declarator" | "declarator"
                    ) && !self.source[self.graph.nodes[p].bytes.start..node.bytes.start]
                        .contains('=')
                })
        }) {
            return Err("A declaration shadows this LÖVE input.");
        }
        let suffix = match output {
            "width" => ".x",
            "height" => ".y",
            "size" => ".xy",
            _ => "",
        };
        Ok((port.ty, format!("{}{suffix}", input.symbol)))
    }

    fn source_value(&mut self, edge: &Endpoint) -> Result<(&'static str, String)> {
        let (index, n) = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .find(|(_, n)| n.id == edge.from)
            .ok_or("The source socket has changed.")?;
        let s = self.socket;
        if let Some(u) = &n.uniform {
            if index >= s.owner
                || u.shadowed.contains(&s.owner)
                || self
                    .graph
                    .nodes
                    .iter()
                    .filter(|n| n.uniform.as_ref().is_some_and(|other| other.name == u.name))
                    .count()
                    != 1
            {
                return Err("This uniform is shadowed or unavailable here.");
            }
            return Ok((
                sockets::ty(&u.ty).ok_or("Unsupported uniform type.")?,
                u.name.clone(),
            ));
        }
        let from = n.socket.ok_or("Choose a resolved value.")?;
        if from.block != s.block
            || from.owner != s.owner
            || from.statement > s.statement
            || n.bytes.contains(&self.target.bytes.start)
            || self.target.bytes.contains(&n.bytes.start)
        {
            return Err("Choose an earlier independent value in the same block.");
        }
        if n.kind == "parameter_declaration" {
            let port = self.graph.nodes[from.owner]
                .function
                .as_ref()
                .and_then(|f| f.ports.get(n.parameter_index?))
                .ok_or("Choose an input boundary.")?;
            return Ok((from.ty, port.name.clone()));
        }
        let value = &self.source[n.bytes.clone()];
        if n.kind == "identifier"
            && from.input
            && n.parent
                .is_none_or(|p| self.graph.nodes[p].kind != "declarator")
        {
            return Ok((from.ty, value.to_owned()));
        }
        if let Some(name) = self.cache.get(&n.id) {
            return Ok((from.ty, name.clone()));
        }
        if !from.input
            || self
                .replacements
                .iter()
                .any(|(&start, (end, _))| start < n.bytes.end && *end > n.bytes.start)
        {
            return Err("Cannot move overlapping expressions.");
        }
        // Reuse an existing local initializer rather than promote it again.
        if n.parent
            .is_some_and(|p| self.graph.nodes[p].kind == "declarator")
        {
            if from.statement >= s.statement {
                return Err("A local must precede its consumer.");
            }
            let prefix = self.source[from.statement..n.bytes.start]
                .trim_end()
                .strip_suffix('=')
                .ok_or("Choose a simple local.")?;
            let mut parts = prefix.split_whitespace();
            let name = parts.nth(1).ok_or("Choose a named local.")?;
            if parts.next().is_some()
                || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                || self.graph.nodes.iter().any(|other| {
                    other.bytes.start >= n.bytes.end
                        && other.bytes.start < s.statement
                        && other.kind == "identifier"
                        && &self.source[other.bytes.clone()] == name
                        && !other
                            .socket
                            .is_some_and(|read| read.input && read.binding == Some(index))
                })
            {
                return Err("The local may have changed before this input.");
            }
            return Ok((from.ty, name.into()));
        }
        let name = self.temporary(from.statement, from.ty, value)?;
        self.replacements
            .insert(n.bytes.start, (n.bytes.end, name.clone()));
        self.cache.insert(n.id.clone(), name.clone());
        Ok((from.ty, name))
    }

    fn resolve(
        &mut self,
        chain: &Chain,
        edge: &Endpoint,
        depth: usize,
    ) -> Result<(&'static str, String)> {
        if depth > 24 || !self.visiting.insert(edge.from.clone()) {
            return Err("A draft chain is cyclic or deeper than 24 nodes.");
        }
        if let Some(call) = self
            .graph
            .nodes
            .iter()
            .find(|n| n.id == edge.from && !n.results.is_empty())
        {
            let origin = call.socket.ok_or("Choose a typed helper call.")?;
            let index = if edge.output == "out" {
                0
            } else {
                edge.output
                    .strip_prefix("result")
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or("Choose a helper output.")?
            };
            let result = call.results.get(index).ok_or("Unknown helper output.")?;
            if origin.block != self.socket.block
                || origin.statement >= self.socket.statement
                || self.graph.nodes.iter().any(|n| {
                    n.kind == "identifier"
                        && n.bytes.start >= call.bytes.end
                        && n.bytes.start < self.socket.statement
                        && self.source[n.bytes.clone()] == result.name
                        && !n
                            .socket
                            .is_some_and(|s| s.input && n.result_source.is_some())
                })
            {
                return Err("Choose a later consumer of an unchanged helper result.");
            }
            self.visiting.remove(&edge.from);
            return Ok((
                sockets::ty(&result.ty).ok_or("Unsupported result type.")?,
                result.name.clone(),
            ));
        }
        let (ty, mut value) = if let Some(draft) = chain.nodes.iter().find(|d| d.id == edge.from) {
            let op = operations()
                .iter()
                .find(|op| op.id == draft.operation)
                .ok_or("Unknown shader operation.")?;
            let output = op
                .outputs
                .iter()
                .find(|o| o.id == edge.output)
                .ok_or("Unknown output socket.")?;
            if op.stage != "any" && op.stage != self.socket.stage {
                return Err("This operation is unavailable in this shader stage.");
            }
            if op.love.is_some() {
                if !draft.values.is_empty() || !draft.links.is_empty() {
                    return Err("LÖVE inputs have no editable defaults.");
                }
                let result = self.supplied_value(op, &edge.output)?;
                self.cache.insert(draft.id.clone(), String::new());
                self.visiting.remove(&edge.from);
                return Ok(result);
            }
            let value = if let Some(cached) = self.cache.get(&draft.id) {
                cached.clone()
            } else {
                let mut expr = self.evaluate(chain, draft, op, depth)?;
                if op.outputs.len() > 1
                    || self.uses.get(&draft.id).copied().unwrap_or(0) > 1 && output.ty != "Image"
                {
                    let ty = if op.outputs.len() > 1 {
                        op.inputs[0].ty
                    } else {
                        output.ty
                    };
                    expr = self.temporary(self.socket.statement, ty, &expr)?;
                }
                self.cache.insert(draft.id.clone(), expr.clone());
                expr
            };
            (output.ty, value)
        } else {
            if let Some((id, _)) = self
                .graph
                .nodes
                .iter()
                .find(|n| n.id == edge.from)
                .and_then(|n| n.socket?.love)
            {
                let op = operations()
                    .iter()
                    .find(|op| op.id == id)
                    .ok_or("Unknown LÖVE input.")?;
                self.visiting.remove(&edge.from);
                return self.supplied_value(op, &edge.output);
            }
            let (ty, value) = self.source_value(edge)?;
            (channel(ty, &edge.output)?, value)
        };
        self.visiting.remove(&edge.from);
        if edge.output != "out" {
            value.push('.');
            value.push_str(&edge.output);
        }
        Ok((ty, value))
    }

    fn evaluate(
        &mut self,
        chain: &Chain,
        draft: &Draft,
        op: &Operation,
        depth: usize,
    ) -> Result<String> {
        if draft
            .links
            .keys()
            .chain(draft.values.keys())
            .any(|id| !op.inputs.iter().any(|p| p.id == *id))
            || op.constant && !draft.links.is_empty()
        {
            return Err("Unknown or read-only input.");
        }
        let f = self.graph.nodes[self.socket.owner]
            .function
            .as_ref()
            .unwrap();
        if op.stage != "any"
            && self.graph.nodes.iter().any(|n| {
                n.kind == "identifier"
                    && n.parent
                        .is_some_and(|p| self.graph.nodes[p].kind == "declarator")
                    && n.parent.is_some_and(|p| {
                        !self.source[self.graph.nodes[p].bytes.start..n.bytes.start].contains('=')
                    })
                    && self.graph.nodes[self.socket.owner]
                        .bytes
                        .contains(&n.bytes.start)
                    && f.inputs
                        .iter()
                        .any(|name| name == &self.source[n.bytes.clone()])
            })
        {
            return Err("A local shadows a stage input.");
        }
        let mut args = Vec::new();
        for input in &op.inputs {
            let mut value = if let Some(link) = draft.links.get(&input.id) {
                let (ty, value) = self.resolve(chain, link, depth + 1)?;
                if ty != input.ty {
                    return Err("Socket types do not match. Choose an explicit bridge.");
                }
                value
            } else if let Some(value) = draft.values.get(&input.id) {
                if input.ty != "float" {
                    return Err("Only scalar defaults accept numeric edits.");
                }
                literal(value)?
            } else {
                match input.default {
                    "sprite" | "position" => f.inputs[1].clone(),
                    "matrix" => f.inputs[0].clone(),
                    "uv" => f.inputs[2].clone(),
                    number if input.ty == "float" => number.to_owned(),
                    number => format!("{}({number})", input.ty),
                }
            };
            if matches!(
                (op.id, input.id.as_str()),
                ("vertexWave2D", "pos" | "time" | "amp" | "freq")
                    | ("normalize", "vec")
                    | ("remap", "inmin")
            ) && value.contains('(')
            {
                value = self.temporary(self.socket.statement, input.ty, &value)?;
            }
            args.push(value);
        }
        op.expression(&args, &f.inputs)
    }

    fn bridge(&mut self, kind: &str, ty: &str, v: String) -> Result<String> {
        let old = &self.source[self.target.bytes.clone()];
        let to = self.socket.ty;
        match (kind, ty, to) {
            ("combine", "float", "vec2" | "vec3" | "vec4") => Ok(format!("{to}({v})")),
            ("combine", "vec2", "vec3") => Ok(format!("vec3({v}, 0.0)")),
            ("combine", "vec2", "vec4") => Ok(format!("vec4({v}, 0.0, 1.0)")),
            ("combine", "vec3", "vec4") => Ok(format!("vec4({v}, 1.0)")),
            ("scale", "float", "vec2" | "vec3" | "vec4") => Ok(format!("(({old}) * {v})")),
            ("mix", a, b) if a == b && matches!(a, "float" | "vec2" | "vec3" | "vec4") => {
                Ok(format!("mix({old}, {v}, 0.5)"))
            }
            ("sample", "Image", "vec4") if self.socket.stage == "pixel" => {
                let f = self.graph.nodes[self.socket.owner]
                    .function
                    .as_ref()
                    .unwrap();
                Ok(format!("Texel({v}, {})", f.inputs[2]))
            }
            ("multiply", "vec4", "vec4") => Ok(format!("(({old}) * {v})")),
            ("over", "vec4", "vec4") => {
                let fg = self.temporary(self.socket.statement, "vec4", &v)?;
                let bg = self.temporary(self.socket.statement, "vec4", old)?;
                let alpha = self.temporary(
                    self.socket.statement,
                    "float",
                    &format!("{fg}.a + {bg}.a * (1.0 - {fg}.a)"),
                )?;
                Ok(format!("vec4(({fg}.rgb * {fg}.a + {bg}.rgb * {bg}.a * (1.0 - {fg}.a)) / max({alpha}, 0.000001), {alpha})"))
            }
            _ => Err("This bridge cannot connect those sockets."),
        }
    }

    fn patch(mut self, value: String) -> Result<ShaderPatch> {
        let t = self.target;
        let mut start = t.bytes.start;
        self.replacements.insert(start, (t.bytes.end, value));
        if let Some(&first) = self.statements.keys().next() {
            start = start.min(first);
        }
        if let Some(&first) = self.replacements.keys().next() {
            start = start.min(first);
        }
        let end = self.replacements.values().map(|(e, _)| *e).max().unwrap();
        let mut body = self.source[start..end].to_owned();
        let mut offsets: BTreeSet<_> = self
            .statements
            .keys()
            .chain(self.replacements.keys())
            .copied()
            .collect();
        while let Some(pos) = offsets.pop_last() {
            if let Some((end, v)) = self.replacements.get(&pos) {
                body.replace_range(pos - start..end - start, v);
            }
            if let Some(lines) = self.statements.get(&pos) {
                let indent = self.source[..pos].rsplit('\n').next().unwrap_or_default();
                let sep = if indent.trim().is_empty() {
                    format!(
                        "{}{indent}",
                        if self.source.contains("\r\n") {
                            "\r\n"
                        } else {
                            "\n"
                        }
                    )
                } else {
                    " ".to_owned()
                };
                body.insert_str(pos - start, &(lines.join(&sep) + &sep));
            }
        }
        wires::checked_patch(self.source, start..end, body)
    }
}

pub(super) fn connect(
    source: &str,
    graph: &ShaderGraph,
    target: &GraphNode,
    chain: &Chain,
) -> Result<ShaderPatch> {
    let socket = target
        .socket
        .filter(|s| s.input)
        .ok_or("Choose a typed input in a complete, straight-line statement.")?;
    if chain.nodes.len() > 64
        || (!statement_safe(graph, source, socket.statement)
            && !super::subgraph::input_statement(source, graph, target))
    {
        return Err("Choose at most 64 operations and a statement without side effects.");
    }
    let mut ids = BTreeSet::new();
    let mut uses = BTreeMap::new();
    for d in &chain.nodes {
        if !d.id.starts_with("draft-")
            || !ids.insert(&d.id)
            || d.links.len() > 8
            || d.values.len() > 8
        {
            return Err("Invalid or duplicate draft.");
        }
        for edge in d.links.values() {
            *uses.entry(edge.from.clone()).or_default() += 1;
        }
    }
    let mut planner = Planner {
        source,
        graph,
        target,
        socket,
        uses,
        names: source
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .map(String::from)
            .collect(),
        statements: BTreeMap::new(),
        replacements: BTreeMap::new(),
        cache: BTreeMap::new(),
        visiting: BTreeSet::new(),
    };
    let (ty, mut value) = planner.resolve(chain, &chain.root, 1)?;
    if ids.iter().any(|id| !planner.cache.contains_key(*id)) {
        return Err("Unreachable draft in chain.");
    }
    if let Some(bridge) = &chain.bridge {
        value = planner.bridge(bridge, ty, value)?;
    } else if ty != socket.ty {
        return Err("The target requires a matching type.");
    }
    if value.starts_with('-') && source[..target.bytes.start].ends_with('-') {
        value = format!("({value})");
    }
    // The patch spans the original text between an inserted temporary
    // and its use. Only generated code can introduce a new name collision.
    let calls: BTreeSet<_> = std::iter::once(&value)
        .chain(planner.statements.values().flatten())
        .chain(planner.replacements.values().map(|(_, expr)| expr))
        .flat_map(|expr| {
            expr.match_indices('(').map(move |(offset, _)| {
                expr[..offset]
                    .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                    .next()
                    .unwrap()
            })
        })
        .collect();
    for n in &graph.nodes {
        if n.kind == "identifier"
            && n.parent.is_some_and(|p| {
                matches!(
                    graph.nodes[p].kind,
                    "function_declarator" | "declarator" | "parameter_declaration"
                )
            })
        {
            let name = &source[n.bytes.clone()];
            if calls.contains(name) {
                return Err("A declared name conflicts with this operation.");
            }
        }
    }
    planner.patch(value)
}

pub(super) fn disconnect(target: &GraphNode) -> Result<ShaderPatch> {
    let socket = target
        .socket
        .filter(|s| s.input)
        .ok_or("Choose a typed input.")?;
    let value = match socket.ty {
        "float" => "0.0",
        "vec2" => "vec2(0.0)",
        "vec3" => "vec3(0.0)",
        "vec4" => "vec4(0.0)",
        "mat3" => "mat3(1.0)",
        "mat4" => "mat4(1.0)",
        "bool" => "false",
        _ => return Err("Choose a replacement binding before disconnecting."),
    };
    // The complete selection is reparsed once by removal::remove.
    Ok(ShaderPatch {
        bytes: target.bytes.clone(),
        new_text: value.to_owned(),
    })
}
