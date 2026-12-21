//! Resolve a bounded DAG against one snapshot, then return a single text patch.
mod examples;
use super::templates;
use super::{
    catalog::Operation, operations, sockets, wires, GraphNode, ShaderGraph, ShaderPatch, Socket,
};
pub use examples::operation_examples;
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
    #[serde(default)]
    insert: bool,
    #[serde(default, rename = "trackOrigins")]
    track_origins: bool,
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
    #[serde(default, rename = "resultName")]
    result_name: Option<String>,
    #[serde(default)]
    values: BTreeMap<String, String>,
    #[serde(default)]
    links: BTreeMap<String, Endpoint>,
}

struct Planner<'a> {
    source: &'a str,
    graph: &'a ShaderGraph,
    destination: Option<(&'a GraphNode, Socket)>,
    owner: Option<usize>,
    stage: &'static str,
    statement: usize,
    excerpts: BTreeMap<usize, usize>,
    names: BTreeSet<String>,
    statements: BTreeMap<usize, Vec<String>>,
    replacements: BTreeMap<usize, (usize, String)>,
    definitions: super::recipes::Definitions,
    results: BTreeMap<String, BTreeMap<String, String>>,
    cache: BTreeMap<String, String>,
    visiting: BTreeSet<String>,
    uses: BTreeMap<String, usize>,
    track_origins: bool,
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
        ("vec4", "rgb") => Ok("vec3"),
        ("vec2", "xy" | "yx") => Ok("vec2"),
        ("vec2" | "vec3" | "vec4", "x" | "y")
        | ("vec3" | "vec4", "z" | "r" | "g" | "b")
        | ("vec4", "a" | "w") => Ok("float"),
        _ => Err("Choose an available output channel."),
    }
}

// Authored operands can be lower precedence than a surrounding draft
// operator or its output swizzle. Use the same grouping for all three paths.
fn grouped(node: &GraphNode, text: String) -> String {
    if node.kind == "binary_expression" {
        format!("({text})")
    } else {
        text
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
                && ((n.macro_invocation || n.kind == "function_call")
                    && !n.pure_macro
                    && n.builtin.is_none()
                    && !super::ports::constructor(&source[n.bytes.clone()])
                    && !super::recipes::pure_call(&graph.nodes, n)
                    || n.kind == "assignment_expression" && n.bytes.start != start)
        })
}

// Catalog formatting may reorder, duplicate or hoist an argument. Carry
// nested boundaries through that same formatting, never match text after
// the fact. NUL is absent from the source and all validated operands.
// Strip every boundary before parse, size checks or returning the patch.
type DraftRanges = Vec<(usize, std::ops::Range<usize>)>;

fn unmark(body: &str) -> Result<(String, DraftRanges)> {
    let mut text = String::with_capacity(body.len());
    let mut ranges = Vec::new();
    let mut stack = Vec::new();
    let mut parts = body.split('\0');
    const INVALID: &str = "Could not locate the connected shader operations.";
    while let Some(part) = parts.next() {
        text.push_str(part);
        let Some(marker) = parts.next() else { break };
        if marker == "/" {
            let (index, start) = stack.pop().ok_or(INVALID)?;
            ranges.push((index, start..text.len()));
        } else {
            stack.push((marker.parse().map_err(|_| INVALID)?, text.len()));
        }
    }
    if !stack.is_empty() {
        return Err(INVALID);
    }
    Ok((text, ranges))
}

impl Planner<'_> {
    fn mark(&self, chain: &Chain, draft: &Draft, value: String) -> String {
        if !self.track_origins {
            return value;
        }
        let index = chain.nodes.iter().position(|d| d.id == draft.id).unwrap();
        format!("\0{index}\0{value}\0/\0")
    }

    fn local_name(&mut self) -> String {
        (1..)
            .map(|i| format!("tuaWire{i}"))
            .find(|n| self.names.insert(n.clone()))
            .unwrap()
    }

    // A placed Float Constant keeps its card by staying a variable. A
    // local's own initializer already has an editable card.
    fn keeps_constant(&self, chain: &Chain, draft: &Draft) -> bool {
        draft.operation == "float"
            && self.destination.is_some_and(|(target, _)| {
                chain.root.from != draft.id
                    || chain.bridge.is_some()
                    || target
                        .parent
                        .is_none_or(|p| self.graph.nodes[p].kind != "declarator")
            })
    }

    fn temporary(&mut self, start: usize, ty: &str, value: &str) -> Result<String> {
        // connect already proved the destination statement, including the
        // checked helper-input case. Hoisting at a different source site
        // requires its own proof. Never hoist out of short-circuit operands.
        if ty == "Image"
            || (start != self.statement && !statement_safe(self.graph, self.source, start))
        {
            return Err("Sharing would move an evaluation across a side effect or branch.");
        }
        let name = self.local_name();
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
        if op.stage != "any" && op.stage != self.stage {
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

    // Include only the earlier declarations reached through proven value
    // flow. Preserve their spelling and order, including inline comments.
    fn include_statement(&mut self, start: usize) {
        if self.excerpts.contains_key(&start) || self.excerpts.len() >= 64 {
            return;
        }
        if let Some(n) = self.graph.nodes.iter().find(|n| {
            n.bytes.start == start && matches!(n.kind, "local_declaration" | "expression_statement")
        }) {
            self.excerpts.insert(start, n.bytes.end);
            self.trace_inputs(n);
        }
    }

    fn trace_inputs(&mut self, node: &GraphNode) {
        for n in &self.graph.nodes {
            if !node.bytes.contains(&n.bytes.start) {
                continue;
            }
            if let Some(producer) = n
                .socket
                .and_then(|s| s.flow)
                .map(|p| p.0)
                .or_else(|| n.result_source.map(|p| p.0))
            {
                if let Some(port) = self.graph.nodes[producer].socket {
                    if port.statement < node.bytes.start {
                        self.include_statement(port.statement);
                    }
                }
            }
        }
    }

    // Reusing the spelling of an earlier read is safe only while that
    // binding still has the same value. Unknown uses may be out arguments.
    fn unchanged(&self, name: &str, binding: Option<usize>, start: usize) -> Result<()> {
        for other in &self.graph.nodes {
            if other.kind != "identifier"
                || !(start..self.statement).contains(&other.bytes.start)
                || &self.source[other.bytes.clone()] != name
            {
                continue;
            }
            if other.socket.is_none_or(|read| read.binding != binding)
                || !sockets::proven_read(&self.graph.nodes, other)
            {
                return Err("The value may have changed before this input.");
            }
        }
        Ok(())
    }

    fn source_value(&mut self, edge: &Endpoint) -> Result<(&'static str, String)> {
        let (index, n) = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .find(|(_, n)| n.id == edge.from)
            .ok_or("The source socket has changed.")?;
        if let Some(ty) = n.macro_type {
            let name = &self.graph.nodes[index + 1];
            return Ok((ty, self.source[name.bytes.clone()].to_owned()));
        }
        let Some((target, s)) = self.destination else {
            if let Some(u) = &n.uniform {
                return Ok((
                    sockets::ty(&u.ty).ok_or("Unknown uniform type.")?,
                    u.name.clone(),
                ));
            }
            if let Some(w) = &n.wire {
                if n.numeric || n.builtin.is_some() || n.kind == "bool_literal" {
                    self.trace_inputs(n);
                    return Ok((w.scalar, self.source[n.bytes.clone()].to_owned()));
                }
            }
            let port = n.socket.ok_or("Choose a typed shader output.")?;
            if n.kind == "parameter_declaration" {
                let name = self.graph.nodes[port.owner]
                    .function
                    .as_ref()
                    .and_then(|f| f.inputs.get(n.parameter_index?))
                    .ok_or("Choose a named parameter.")?;
                return Ok((port.ty, name.clone()));
            }
            if !port.input {
                return Err("Choose a resolved value.");
            }
            self.trace_inputs(n);
            return Ok((port.ty, grouped(n, self.source[n.bytes.clone()].to_owned())));
        };
        if let Some(u) = &n.uniform {
            if index >= s.owner
                || u.shadowed.contains(&s.owner)
                || self
                    .graph
                    .nodes
                    .iter()
                    .filter(|n| {
                        n.uniform.as_ref().is_some_and(|other| {
                            other.name == u.name && !other.shadowed.contains(&s.owner)
                        })
                    })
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
        // A value macro means the same wherever its `#define` applies, which
        // `directives::verify` checks. A local that holds it goes by its name.
        if n.constant.is_some()
            && n.id != target.id
            && n.parent
                .is_none_or(|p| self.graph.nodes[p].kind != "declarator")
        {
            return Ok((from.ty, self.source[n.bytes.clone()].to_owned()));
        }
        if from.block != s.block
            || from.owner != s.owner
            || from.statement > s.statement
            || n.bytes.contains(&target.bytes.start)
            || target.bytes.contains(&n.bytes.start)
        {
            return Err("Choose an earlier independent value in the same block.");
        }
        if n.kind == "parameter_declaration" {
            let port = self.graph.nodes[from.owner]
                .function
                .as_ref()
                .and_then(|f| f.ports.get(n.parameter_index?))
                .ok_or("Choose an input boundary.")?;
            self.unchanged(&port.name, None, n.bytes.end)?;
            return Ok((from.ty, port.name.clone()));
        }
        let value = &self.source[n.bytes.clone()];
        if n.kind == "identifier"
            && from.input
            && n.parent
                .is_none_or(|p| self.graph.nodes[p].kind != "declarator")
        {
            self.unchanged(value, from.binding, n.bytes.end)?;
            return Ok((from.ty, value.to_owned()));
        }
        if let Some(name) = self.cache.get(&n.id) {
            return Ok((from.ty, name.clone()));
        }
        if (!from.input && from.local.is_none())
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
            {
                return Err("Choose a named local.");
            }
            self.unchanged(name, Some(index), n.bytes.end)?;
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
        if let Some((call_index, call)) = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .find(|(_, n)| n.id == edge.from && !n.results.is_empty())
        {
            let origin = call.socket.ok_or("Choose a typed helper call.")?;
            let lane = call.results.len() == 1 && edge.output != "out";
            let index = if edge.output == "out" || lane {
                0
            } else {
                edge.output
                    .strip_prefix("result")
                    .and_then(|s| s.parse::<usize>().ok())
                    .ok_or("Choose a helper output.")?
            };
            let result = call.results.get(index).ok_or("Unknown helper output.")?;
            if self.destination.is_none() {
                self.trace_inputs(call);
                self.include_statement(origin.statement);
            }
            if self.destination.is_some_and(|(_, socket)| {
                origin.block != socket.block
                    || origin.statement >= self.statement
                    || self
                        .unchanged(&result.name, Some(call_index), call.bytes.end)
                        .is_err()
            }) {
                return Err("Choose a later consumer of an unchanged helper result.");
            }
            self.visiting.remove(&edge.from);
            return if lane {
                Ok((
                    channel(&result.ty, &edge.output)?,
                    format!("{}.{}", result.name, edge.output),
                ))
            } else {
                Ok((
                    sockets::ty(&result.ty).ok_or("Unsupported result type.")?,
                    result.name.clone(),
                ))
            };
        }
        let (ty, mut value) = if let Some(draft) = chain.nodes.iter().find(|d| d.id == edge.from) {
            let op = operations()
                .iter()
                .find(|op| op.id == draft.operation)
                .or_else(|| templates::operation(&draft.operation))
                .ok_or("Unknown shader operation.")?;
            // A channel selects a lane of the single computed value.
            // Multi-result operations have their own explicit port IDs.
            let single = op.outputs.len() == 1 && op.love.is_none();
            let output = op
                .outputs
                .iter()
                .find(|o| single || o.id == edge.output)
                .ok_or("Unknown output socket.")?;
            let selected = if single {
                channel(output.ty, &edge.output)?
            } else {
                output.ty
            };
            if op.stage != "any" && op.stage != self.stage {
                return Err("This operation is unavailable in this shader stage.");
            }
            if op.love.is_some() {
                if !draft.values.is_empty()
                    || !draft.links.is_empty()
                    || draft.result_name.is_some()
                {
                    return Err("LÖVE inputs have no editable defaults.");
                }
                let (ty, expr) = self.supplied_value(op, &edge.output)?;
                let result = (ty, self.mark(chain, draft, expr));
                self.cache.insert(draft.id.clone(), String::new());
                self.visiting.remove(&edge.from);
                return Ok(result);
            }
            let value = if let Some(cached) = self.cache.get(&draft.id) {
                cached.clone()
            } else {
                let mut expr = self.evaluate(chain, draft, op, depth)?;
                // Multi-result helpers already marked their invocation before
                // assigning the primary result and out parameters.
                if !self.results.contains_key(&draft.id) {
                    expr = self.mark(chain, draft, expr);
                }
                let kept = if draft.result_name.is_none() && self.keeps_constant(chain, draft) {
                    std::iter::once("value".to_owned())
                        .chain((2..).map(|i| format!("value{i}")))
                        .find(|name| self.names.insert(name.clone()))
                } else {
                    None
                };
                if let Some(name) = draft.result_name.as_ref().or(kept.as_ref()) {
                    if !single || !matches!(output.ty, "float" | "vec2" | "vec3" | "vec4") {
                        return Err("Name a single numeric result.");
                    }
                    self.statements
                        .entry(self.statement)
                        .or_default()
                        .push(format!("{} {name} = {expr};", output.ty));
                    expr = name.clone();
                } else if !self.results.contains_key(&draft.id)
                    && (op.outputs.len() > 1
                        || single && edge.output != "out" && !op.inputs.is_empty()
                        || self.uses.get(&draft.id).copied().unwrap_or(0) > 1
                            && output.ty != "Image"
                            && !matches!(
                                op.id,
                                "textureCoords" | "screenCoords" | "vertexColor" | "vertexPosition"
                            ))
                {
                    let ty = if op.outputs.len() > 1 {
                        op.inputs[0].ty
                    } else {
                        output.ty
                    };
                    expr = self.temporary(self.statement, ty, &expr)?;
                }
                self.cache.insert(draft.id.clone(), expr.clone());
                expr
            };
            if let Some(results) = self.results.get(&draft.id) {
                self.visiting.remove(&edge.from);
                return Ok((output.ty, results[&output.id].clone()));
            }
            (selected, value)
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
        let owner = self.owner.map(|i| &self.graph.nodes[i]);
        let inputs = owner
            .and_then(|n| n.function.as_ref())
            .map_or(&[][..], |f| f.inputs.as_slice());
        if op.stage != "any"
            && self.graph.nodes.iter().any(|n| {
                n.kind == "identifier"
                    && n.parent
                        .is_some_and(|p| self.graph.nodes[p].kind == "declarator")
                    && n.parent.is_some_and(|p| {
                        !self.source[self.graph.nodes[p].bytes.start..n.bytes.start].contains('=')
                    })
                    && owner.is_some_and(|f| f.bytes.contains(&n.bytes.start))
                    && inputs
                        .iter()
                        .any(|name| name == &self.source[n.bytes.clone()])
            })
        {
            return Err("A local shadows a stage input.");
        }
        let mut args = Vec::new();
        for input in &op.inputs {
            let mut value = if chain.insert
                && chain.root.from == draft.id
                && op.wire_input.as_ref() == Some(&input.id)
            {
                let (node, socket) = self.destination.ok_or("Choose an existing wire.")?;
                if socket.ty != input.ty {
                    return Err("The wire does not match this operation.");
                }
                // Use the operand at the receiving end. A compact UV wire
                // can represent a local alias and can have other consumers.
                let old = &self.source[node.bytes.clone()];
                grouped(node, old.to_owned())
            } else if let Some(link) = draft.links.get(&input.id) {
                let (ty, value) = self.resolve(chain, link, depth + 1)?;
                if ty != input.ty {
                    return Err("Socket types do not match. Choose an explicit bridge.");
                }
                value
            } else if let Some(value) = draft.values.get(&input.id) {
                if let Some(width) = input.components {
                    if value.len() > 120 || value.split(' ').count() != width {
                        return Err("Supply one finite float per vector component.");
                    }
                    let lanes = value.split(' ').map(literal).collect::<Result<Vec<_>>>()?;
                    format!("{}({})", input.ty, lanes.join(", "))
                } else if input.ty == "float" {
                    literal(value)?
                } else {
                    return Err("Only numeric defaults accept value edits.");
                }
            } else {
                match input.default {
                    _ if op.id.starts_with("sample:") && templates::binds(input) => {
                        templates::bind(
                            self.source,
                            self.graph,
                            self.owner.unwrap(),
                            input,
                            &mut self.definitions,
                        )?
                    }
                    "sprite" | "position" => inputs[1].clone(),
                    "matrix" => inputs[0].clone(),
                    "black" => "vec4(0.0, 0.0, 0.0, 1.0)".into(),
                    "gray" => "vec4(0.5, 0.5, 0.5, 1.0)".into(),
                    "red" => "vec4(1.0, 0.0, 0.0, 1.0)".into(),
                    "green" => "vec4(0.0, 1.0, 0.0, 1.0)".into(),
                    "blue" => "vec4(0.0, 0.0, 1.0, 1.0)".into(),
                    "uv" => inputs[2].clone(),
                    "tilt" => "vec2(0.28, -0.18)".into(),
                    "view" => "vec2(0.25, -0.18)".into(),
                    "light" => "vec2(-0.4, -0.7)".into(),
                    "shadow" => "vec2(0.06, 0.08)".into(),
                    "texel" => format!("Texel({}, {})", inputs[1], inputs[2]),
                    number if input.ty == "float" => number.to_owned(),
                    // Vector defaults are trusted catalog components. Commas
                    // separate ports in the catalog, so spaces separate lanes.
                    lanes => format!("{}({})", input.ty, lanes.replace(' ', ", ")),
                }
            };
            if matches!(
                (op.id, input.id.as_str()),
                ("vertexWave2D", "pos" | "time" | "amp" | "freq")
                    | ("normalize", "vec")
                    | ("remap", "inmin" | "inmax")
            ) && value.contains('(')
            {
                value = self.temporary(self.statement, input.ty, &value)?;
            }
            args.push(value);
        }
        let before = owner.map_or(self.source.len(), |n| n.bytes.start);
        if let Some(template) = templates::find(op.id) {
            template.install(
                self.source,
                self.graph,
                before,
                &mut self.names,
                &mut self.definitions,
            )?;
            return Ok(format!("{}({})", template.symbol, args.join(", ")));
        }
        if let Some(name) = self
            .definitions
            .resolve(op.id, self.graph, before, &mut self.names)?
        {
            // The sprite belongs to the enclosing effect. Pass it explicitly
            // so the ordinary GLSL helper also works with renamed parameters.
            if matches!(
                op.id,
                "spriteTextureSample" | "outline2D" | "maskedWaterDisplace" | "chromaticAberration"
            ) {
                args.push(inputs[1].clone());
            }
            if op.outputs.len() > 1 {
                let mut results = BTreeMap::new();
                for port in op.outputs.iter().skip(1) {
                    let var = self.local_name();
                    self.statements
                        .entry(self.statement)
                        .or_default()
                        .push(format!("{} {var};", port.ty));
                    args.push(var.clone());
                    results.insert(port.id.clone(), var);
                }
                // Bind the primary return and the out parameters in a single
                // invocation even when several consumers use different ports.
                let first = &op.outputs[0];
                let call = format!("{name}({})", args.join(", "));
                let call = self.mark(chain, draft, call);
                let value = self.temporary(self.statement, first.ty, &call)?;
                results.insert(first.id.clone(), value.clone());
                self.results.insert(draft.id.clone(), results);
                return Ok(value);
            }
            return Ok(format!("{name}({})", args.join(", ")));
        }
        op.expression(&args, inputs)
    }

    fn bridge(&mut self, kind: &str, ty: &str, v: String) -> Result<String> {
        let (target, socket) = self.destination.ok_or("A bridge needs a destination.")?;
        let old = &self.source[target.bytes.clone()];
        let to = socket.ty;
        match (kind, ty, to) {
            ("combine", "float", "vec2" | "vec3" | "vec4") => Ok(format!("{to}({v})")),
            ("combine", "vec2", "vec3") => Ok(format!("vec3({v}, 0.0)")),
            ("combine", "vec2", "vec4") => Ok(format!("vec4({v}, 0.0, 1.0)")),
            ("combine", "vec3", "vec4") => Ok(format!("vec4({v}, 1.0)")),
            ("scale", "float", "vec2" | "vec3" | "vec4") => Ok(format!("(({old}) * {v})")),
            ("mix", a, b) if a == b && matches!(a, "float" | "vec2" | "vec3" | "vec4") => {
                Ok(format!("mix({old}, {v}, 0.5)"))
            }
            ("sample", "Image", "vec4") if self.stage == "pixel" => {
                let f = self.graph.nodes[socket.owner].function.as_ref().unwrap();
                Ok(format!("Texel({v}, {})", f.inputs[2]))
            }
            ("multiply", "vec4", "vec4") => Ok(format!("(({old}) * {v})")),
            ("over", "vec4", "vec4") => {
                let fg = self.temporary(self.statement, "vec4", &v)?;
                let bg = self.temporary(self.statement, "vec4", old)?;
                let alpha = self.temporary(
                    self.statement,
                    "float",
                    &format!("{fg}.a + {bg}.a * (1.0 - {fg}.a)"),
                )?;
                Ok(format!("vec4(({fg}.rgb * {fg}.a + {bg}.rgb * {bg}.a * (1.0 - {fg}.a)) / max({alpha}, 0.000001), {alpha})"))
            }
            _ => Err("This bridge cannot connect those sockets."),
        }
    }

    fn patch(mut self, value: String) -> Result<ShaderPatch> {
        let (t, _) = self.destination.ok_or("An edit needs a destination.")?;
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
        if !self.definitions.code.is_empty() {
            let owner = &self.graph.nodes[self.owner.unwrap()];
            // New helpers and uniforms must remain outside the stage guard.
            let at = owner
                .parent
                .map_or(owner.bytes.start, |p| self.graph.nodes[p].bytes.start);
            let mut prefix = self.definitions.code.join("\n\n") + "\n\n";
            if self.source.contains("\r\n") {
                prefix = prefix.replace('\n', "\r\n");
            }
            body = prefix + &self.source[at..start] + &body;
            start = at;
        }
        if !self.track_origins {
            return wires::checked_patch(self.source, start..end, body);
        }
        let (text, ranges) = unmark(&body)?;
        let mut patch = wires::checked_patch(self.source, start..end, text)?;
        patch.draft_ranges = ranges;
        Ok(patch)
    }
}

/// Evaluate the same typed chain as a connection, without a destination,
/// moving any source expression, or manufacturing a document edit.
pub fn preview_chain(source: &str, graph: &ShaderGraph, chain: &Chain) -> Result<String> {
    if graph.truncated || graph.incomplete || chain.insert || chain.bridge.is_some() {
        return Err("Choose a complete expression without a bridge.");
    }
    let (planner, _, value) = plan(source, graph, None, chain)?;
    let mut lines: Vec<&str> = planner
        .excerpts
        .into_iter()
        .map(|(a, b)| &source[a..b])
        .collect();
    lines.splice(0..0, planner.definitions.code.iter().map(String::as_str));
    lines.extend(planner.statements.values().flatten().map(String::as_str));
    lines.push(&value);
    Ok(lines.join("\n"))
}

fn plan<'a>(
    source: &'a str,
    graph: &'a ShaderGraph,
    destination: Option<(&'a GraphNode, Socket)>,
    chain: &Chain,
) -> Result<(Planner<'a>, &'static str, String)> {
    if chain.nodes.len() > 64 {
        return Err("Choose at most 64 operations.");
    }
    let mut ids = BTreeSet::new();
    let mut uses = BTreeMap::new();
    for d in &chain.nodes {
        if !d.id.starts_with("draft-")
            || !ids.insert(&d.id)
            || d.links.len() > 16
            || d.values.len() > 16
        {
            return Err("Invalid or duplicate draft.");
        }
        for edge in d.links.values() {
            *uses.entry(edge.from.clone()).or_default() += 1;
        }
    }
    let mut owner = destination.map(|(_, s)| s.owner);
    if destination.is_none() {
        for edge in
            std::iter::once(&chain.root).chain(chain.nodes.iter().flat_map(|d| d.links.values()))
        {
            if let Some(s) = graph
                .nodes
                .iter()
                .find(|n| n.id == edge.from)
                .and_then(|n| n.socket)
            {
                if owner.replace(s.owner).is_some_and(|i| i != s.owner) {
                    return Err("Choose values from one function.");
                }
            }
        }
        if owner.is_none() {
            let required = chain
                .nodes
                .iter()
                .filter_map(|d| {
                    operations()
                        .iter()
                        .find(|op| op.id == d.operation && op.stage != "any")
                        .or_else(|| templates::operation(&d.operation))
                })
                .map(|op| op.stage)
                .next();
            if let Some(stage) = required {
                owner = graph.nodes.iter().position(|n| {
                    n.function
                        .as_ref()
                        .is_some_and(|f| sockets::stage(f) == stage)
                });
            }
        }
    }
    let stage = owner
        .and_then(|i| graph.nodes[i].function.as_ref())
        .map_or("any", sockets::stage);
    let mut planner = Planner {
        source,
        graph,
        destination,
        owner,
        stage,
        statement: destination.map_or(source.len(), |(_, s)| s.statement),
        excerpts: BTreeMap::new(),
        uses,
        track_origins: destination.is_some() && chain.track_origins && !source.contains('\0'),
        names: source
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .map(String::from)
            .collect(),
        statements: BTreeMap::new(),
        replacements: BTreeMap::new(),
        definitions: Default::default(),
        results: BTreeMap::new(),
        cache: BTreeMap::new(),
        visiting: BTreeSet::new(),
    };
    for name in chain.nodes.iter().filter_map(|d| d.result_name.as_ref()) {
        super::controls::check_result_name(graph, name)?;
        if !planner.names.insert(name.clone()) {
            return Err("Choose a different result name for each calculation.");
        }
    }
    let (ty, value) = planner.resolve(chain, &chain.root, 1)?;
    if ids.iter().any(|id| !planner.cache.contains_key(*id)) {
        return Err("Unreachable draft in chain.");
    }
    Ok((planner, ty, value))
}

pub(super) fn insert_on_wire(
    source: &str,
    graph: &ShaderGraph,
    target: &GraphNode,
    operation: &str,
) -> Result<ShaderPatch> {
    if let Some(name) = operation.strip_prefix("call:") {
        return super::subgraph::wrap_wire(source, graph, target, name);
    }
    let draft = Draft {
        id: "draft-wire".into(),
        operation: operation.into(),
        result_name: None,
        links: BTreeMap::new(),
        values: BTreeMap::new(),
    };
    let chain = Chain {
        root: Endpoint {
            from: draft.id.clone(),
            output: "out".into(),
        },
        nodes: vec![draft],
        bridge: None,
        insert: true,
        track_origins: false,
    };
    connect(source, graph, target, &chain)
}

/// Bypass the old operation and wrap the receiving operand in a single
/// patch. Keep both operands at their original evaluation sites.
pub(super) fn move_on_wire(
    source: &str,
    graph: &ShaderGraph,
    target: &GraphNode,
    from: &str,
) -> Result<ShaderPatch> {
    let op = graph
        .nodes
        .iter()
        .find(|n| n.id == from)
        .ok_or("The operation changed.")?;
    let socket = op.socket.ok_or("Choose a movable operation.")?;
    let arg = &graph.nodes[socket
        .move_input
        .ok_or("Choose an operation with one movable input.")?];
    let safe = |node: &GraphNode| {
        node.socket.is_some_and(|s| {
            s.input
                && s.ty == socket.ty
                && s.owner == socket.owner
                && s.block == socket.block
                && (statement_safe(graph, source, s.statement)
                    || super::subgraph::input_statement(source, graph, node))
        })
    };
    if graph.incomplete
        || graph.truncated
        // Checking the argument also verifies dependencies of an enclosing
        // helper call before allowing the call to change statements.
        || !safe(arg)
        || !safe(target)
        || target.id == op.id
        || target.id == arg.id
        || target
            .socket
            .is_some_and(|s| s.binding.is_some_and(|i| graph.nodes[i].id == from))
    {
        return Err("Choose a different, matching wire in the same block.");
    }

    if op.kind == "function_call" {
        let name = source[op.bytes.clone()].split('(').next().unwrap().trim();
        if graph.nodes.iter().any(|n| {
            n.kind == "identifier"
                && n.parent.is_some_and(|p| {
                    matches!(graph.nodes[p].kind, "declarator" | "parameter_declaration")
                })
                && &source[n.bytes.clone()] == name
        }) {
            return Err("A declared name conflicts with this operation.");
        }
    }
    let wrap = |text: String| {
        let prefix = &source[op.bytes.start..arg.bytes.start];
        let suffix = &source[arg.bytes.end..op.bytes.end];
        let value = if op.kind == "binary_expression" {
            grouped(target, text)
        } else {
            text
        };
        grouped(op, format!("{prefix}{value}{suffix}"))
    };
    let bypass = grouped(arg, source[arg.bytes.clone()].to_owned());
    let inserted = wrap(source[target.bytes.clone()].to_owned());
    let replace_inside = |outer: &GraphNode, inner: &GraphNode, value: &str| {
        let mut text = source[outer.bytes.clone()].to_owned();
        text.replace_range(
            inner.bytes.start - outer.bytes.start..inner.bytes.end - outer.bytes.start,
            value,
        );
        text
    };
    // Two wires on the same expression path have nested source ranges.
    // Rotate the wrappers instead of applying overlapping replacements.
    let (range, text) = if target.bytes.start <= op.bytes.start && op.bytes.end <= target.bytes.end
    {
        (
            target.bytes.clone(),
            wrap(replace_inside(target, op, &bypass)),
        )
    } else if arg.bytes.start <= target.bytes.start && target.bytes.end <= arg.bytes.end {
        (
            op.bytes.clone(),
            grouped(arg, replace_inside(arg, target, &inserted)),
        )
    } else {
        let (a, first, b, last) = if op.bytes.end <= target.bytes.start {
            (op, bypass, target, inserted)
        } else if target.bytes.end <= op.bytes.start {
            (target, inserted, op, bypass)
        } else {
            return Err("Choose a wire outside the operation settings.");
        };
        let middle = &source[a.bytes.end..b.bytes.start];
        (a.bytes.start..b.bytes.end, format!("{first}{middle}{last}"))
    };
    wires::checked_patch(source, range, text)
}

// A transfer can only reuse an existing binding. Introducing temporaries
// for one input would invalidate the remaining destinations in the batch.
pub(super) fn reference(
    source: &str,
    graph: &ShaderGraph,
    target: &GraphNode,
    from: &str,
    output: &str,
) -> Result<String> {
    let socket = target
        .socket
        .filter(|s| s.input)
        .ok_or("Expected a typed input.")?;
    if !statement_safe(graph, source, socket.statement)
        && !super::subgraph::input_statement(source, graph, target)
    {
        return Err("The statement may have side effects.");
    }
    let chain = Chain {
        root: Endpoint {
            from: from.into(),
            output: output.into(),
        },
        nodes: vec![],
        bridge: None,
        insert: false,
        track_origins: false,
    };
    let (planner, ty, value) = plan(source, graph, Some((target, socket)), &chain)?;
    if ty != socket.ty {
        return Err("The target requires a matching type.");
    }
    if !planner.statements.is_empty() || !planner.replacements.is_empty() {
        return Err("Choose a named output.");
    }
    Ok(value)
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
    if chain.insert {
        let root = chain
            .nodes
            .iter()
            .find(|n| n.id == chain.root.from)
            .ok_or("Choose a draft to insert.")?;
        let input = operations()
            .iter()
            .find(|op| op.id == root.operation)
            .and_then(|op| op.wire_input.as_ref())
            .ok_or("Choose an operation with a matching input and output.")?;
        if chain.bridge.is_some() || chain.root.output != "out" || root.links.contains_key(input) {
            return Err("Choose an open wire input without a bridge.");
        }
    }
    let (mut planner, ty, mut value) = plan(source, graph, Some((target, socket)), chain)?;
    if let Some(bridge) = &chain.bridge {
        value = planner.bridge(bridge, ty, value)?;
    } else if ty != socket.ty {
        return Err("The target requires a matching type.");
    }
    if source[..target.bytes.start].ends_with('-') {
        let negative = if planner.track_origins {
            unmark(&value)?.0.starts_with('-')
        } else {
            value.starts_with('-')
        };
        if negative {
            value = format!("({value})");
        }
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
            if calls.contains(name)
                && !planner.definitions.contains(name)
                && !graph.nodes.iter().any(|d| {
                    d.function
                        .as_ref()
                        .is_some_and(|f| f.operation.is_some() && f.name == name)
                })
            {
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
        draft_ranges: Vec::new(),
        extracted_ranges: Vec::new(),
        mapped_nodes: Vec::new(),
        preserve_slots: false,
        bytes: target.bytes.clone(),
        new_text: value.to_owned(),
    })
}
