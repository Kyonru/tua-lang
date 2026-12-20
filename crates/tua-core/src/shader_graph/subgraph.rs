//! A helper is an ordinary top-level GLSL definition. Node indices and
//! result bindings only have meaning within the current syntax projection.
use super::{controls, edit_graph, wires, Function, GraphNode, ShaderGraph, ShaderPatch};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

mod extract;
mod helpers;

type Result<T> = std::result::Result<T, &'static str>;
const UNSAFE: &str = "Choose a straight-line helper with typed inputs, single writes to out parameters and a final return. Edit complex flow in GLSL.";
const CALL: &str = "Cannot prove the types and scope of every call. Edit the signature in GLSL.";
const RECURSIVE: &str = "Use only earlier, non-recursive helpers with unambiguous definitions.";

#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub role: String,
    #[serde(default)]
    pub default: String,
}

pub(super) fn value_type(ty: &str) -> bool {
    matches!(ty, "bool" | "float" | "vec2" | "vec3" | "vec4")
}

fn literal(ty: &str, value: &str) -> bool {
    match ty {
        "float" => {
            value.len() <= 64
                && !value.starts_with('+')
                && wires::scalar(value) == Some("float")
                && value.parse::<f32>().is_ok_and(f32::is_finite)
        }
        "bool" => matches!(value, "true" | "false"),
        _ => false,
    }
}

impl Parameter {
    pub(super) fn parse(arg: &str) -> Option<Self> {
        let words = arg.split_whitespace().collect::<Vec<_>>();
        let (ty, name, role, default) = match words.as_slice() {
            [ty, name] | ["in", ty, name] => (
                *ty,
                *name,
                if matches!(*ty, "Image" | "sampler2D") {
                    "texture"
                } else {
                    "input"
                },
                "",
            ),
            ["out", ty, name] => (*ty, *name, "out", ""),
            [ty, mark, name] => (
                *ty,
                *name,
                "control",
                mark.strip_prefix("/*tua:control=")?.strip_suffix("*/")?,
            ),
            _ => return None,
        };
        if ![ty, name]
            .iter()
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        {
            return None;
        }
        Some(Self {
            name: name.into(),
            ty: ty.into(),
            role: role.into(),
            default: default.into(),
        })
    }

    pub(super) fn valid(&self) -> bool {
        match self.role.as_str() {
            "out" | "input" => value_type(&self.ty) && self.default.is_empty(),
            "texture" => {
                matches!(self.ty.as_str(), "Image" | "sampler2D") && self.default.is_empty()
            }
            "control" => literal(&self.ty, &self.default),
            _ => false,
        }
    }

    fn declaration(&self) -> String {
        let prefix = if self.role == "out" { "out " } else { "" };
        let mark = if self.role == "control" {
            format!("/*tua:control={}*/ ", self.default)
        } else {
            String::new()
        };
        format!("{prefix}{} {mark}{}", self.ty, self.name)
    }
}

#[derive(Serialize, Debug)]
pub struct ResultPort {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String,
    pub label: String,
    pub argument: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage: Option<usize>,
}

// Reconstruct result wires from named local storage. An out argument must
// be an earlier, uninitialized local in the same block with a single writer.
pub(super) fn results(
    nodes: &mut [GraphNode],
    children: &[Vec<usize>],
    owners: &[Option<usize>],
    source: &str,
) {
    let text = |n: &GraphNode| &source[n.bytes.clone()];
    let mut declarations = BTreeMap::new();
    let mut bindings = BTreeMap::new();
    for i in 0..nodes.len() {
        let Some(owner) = owners[i] else { continue };
        let n = &nodes[i];
        if n.kind == "declarator" {
            let [ty, name, ..] = children[i].as_slice() else {
                continue;
            };
            if nodes[*name].kind != "identifier" {
                continue;
            }
            let Some((block, _)) = wires::context(nodes, i) else {
                continue;
            };
            let key = (owner, text(&nodes[*name]));
            let local = (block, text(&nodes[*ty]), children[i].len() == 2, i);
            declarations
                .entry(key)
                .and_modify(|v| *v = None)
                .or_insert(Some(local));
        }
        if n.kind == "identifier" {
            if let Some((block, _)) = wires::context(nodes, i) {
                if let Some(&binding) = bindings.get(&(block, text(n))) {
                    nodes[i].result_source = Some(binding);
                }
            }
            continue;
        }
        let Some(def) = n
            .callee
            .filter(|&idx| idx < owner)
            .and_then(|idx| nodes[idx].function.as_ref())
            .filter(|f| f.helper)
        else {
            continue;
        };
        let Some(parent) = n.parent.filter(|&p| nodes[p].kind == "declarator") else {
            continue;
        };
        let [ty, name, init] = children[parent].as_slice() else {
            continue;
        };
        let [_, list] = children[i].as_slice() else {
            continue;
        };
        let Some((block, _)) = wires::context(nodes, i) else {
            continue;
        };
        let args = &children[*list];
        if *init != i
            || def.output.as_deref() != Some(text(&nodes[*ty]))
            || args.len() != def.ports.len()
        {
            continue;
        }
        let mut ports = vec![ResultPort {
            name: text(&nodes[*name]).into(),
            ty: text(&nodes[*ty]).into(),
            label: "Return".into(),
            argument: None,
            storage: None,
        }];
        for (p, &arg) in def.ports.iter().zip(args).filter(|(p, _)| p.role == "out") {
            let key = text(&nodes[arg]);
            let Some(&(scope, ty, true, storage)) =
                declarations.get(&(owner, key)).and_then(Option::as_ref)
            else {
                ports.clear();
                break;
            };
            if nodes[arg].kind != "identifier"
                || scope != block
                || ty != p.ty
                || bindings.contains_key(&(block, key))
                || ports.iter().any(|r| r.name == key)
            {
                ports.clear();
                break;
            }
            ports.push(ResultPort {
                name: key.into(),
                ty: p.ty.clone(),
                label: p.name.clone(),
                argument: Some(arg),
                storage: Some(storage),
            });
        }
        if let Some(op) = def
            .operation
            .and_then(|id| super::operations().iter().find(|op| op.id == id))
        {
            for (port, output) in ports.iter_mut().zip(&op.outputs) {
                port.label = output.label.into();
            }
        }
        for (j, port) in ports.iter().enumerate() {
            let name = port.argument.unwrap_or(*name);
            bindings.insert((block, text(&nodes[name])), (i, j));
        }
        nodes[i].results = ports;
    }
    // Never turn a call's own arguments (especially its out lvalues) into
    // edges back to that call.
    for i in 0..nodes.len() {
        if nodes[i]
            .result_source
            .is_some_and(|(call, _)| nodes[call].bytes.contains(&nodes[i].bytes.start))
        {
            nodes[i].result_source = None;
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct SubgraphEdit {
    pub kind: String,
    pub name: String,
    pub selection: Vec<String>,
    pub source: String,
    pub arguments: Vec<String>,
    pub ports: Vec<Parameter>,
    #[serde(rename = "replaceInputs")]
    pub replace_inputs: BTreeSet<usize>,
    pub target: String,
}

struct Context<'a> {
    graph: &'a ShaderGraph,
    source: &'a str,
    children: Vec<Vec<usize>>,
    nl: &'static str,
}
impl<'a> Context<'a> {
    fn new(source: &'a str, graph: &'a ShaderGraph) -> Result<Self> {
        if graph.incomplete || graph.truncated || !wires::simple_directives(source) {
            return Err("Use a complete shader without conditional directives or macros.");
        }
        Ok(Self::read(source, graph))
    }
    /// For questions about a shader that may hold stage blocks.
    fn read(source: &'a str, graph: &'a ShaderGraph) -> Self {
        let mut children = vec![vec![]; graph.nodes.len()];
        for (i, n) in graph.nodes.iter().enumerate() {
            if let Some(p) = n.parent.filter(|_| n.kind != "comment") {
                children[p].push(i);
            }
        }
        Self {
            source,
            graph,
            children,
            nl: if source.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            },
        }
    }
    fn n(&self, i: usize) -> &'a GraphNode {
        &self.graph.nodes[i]
    }
    fn text(&self, i: usize) -> &'a str {
        &self.source[self.n(i).bytes.clone()]
    }
    fn index(&self, id: &str) -> Result<usize> {
        self.graph
            .nodes
            .iter()
            .position(|n| n.id == id)
            .ok_or("Select a current shader node.")
    }
    fn within(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        (i + 1..self.graph.nodes.len())
            .take_while(move |&j| self.n(j).bytes.start < self.n(i).bytes.end)
    }
    fn ancestor(&self, mut i: usize, kind: &str) -> Result<usize> {
        while self.n(i).kind != kind {
            i = self.n(i).parent.ok_or(UNSAFE)?;
        }
        Ok(i)
    }
    fn function(&self, i: usize) -> Result<&'a Function> {
        self.n(i)
            .function
            .as_ref()
            .filter(|f| f.helper)
            .ok_or("Choose a unique helper with a typed return and plain input or out ports.")
    }
    fn statements(&self, owner: usize) -> Result<&[usize]> {
        let body = *self.children[owner].last().ok_or(UNSAFE)?;
        let [list] = self.children[body].as_slice() else {
            return Err(UNSAFE);
        };
        if self.n(*list).kind != "statement_list" {
            return Err(UNSAFE);
        }
        Ok(&self.children[*list])
    }
    fn local(&self, stmt: usize) -> Result<(usize, usize, Option<usize>)> {
        let [list] = self.children[stmt].as_slice() else {
            return Err(UNSAFE);
        };
        let [decl] = self.children[*list].as_slice() else {
            return Err(UNSAFE);
        };
        let parts = &self.children[*decl];
        if self.n(*decl).kind != "declarator"
            || !(2..=3).contains(&parts.len())
            || self.n(parts[1]).kind != "identifier"
            || !value_type(self.text(parts[0]))
        {
            return Err(UNSAFE);
        }
        Ok((parts[0], parts[1], parts.get(2).copied()))
    }
    fn args(&self, call: usize) -> Result<&[usize]> {
        let [_, args] = self.children[call].as_slice() else {
            return Err(CALL);
        };
        Ok(&self.children[*args])
    }
    fn name(&self, name: &str) -> Result<()> {
        controls::check_name(self.source, self.graph, name)?;
        if super::ports::signature(name, 1).is_some()
            || super::ports::signature(name, 2).is_some()
            || super::ports::signature(name, 3).is_some()
        {
            return Err("Choose a name distinct from GLSL built-ins.");
        }
        Ok(())
    }
    fn fresh(&self, stem: &str, used: &mut BTreeSet<String>) -> String {
        (1..)
            .map(|i| format!("{stem}{i}"))
            .find(|s| !self.source.contains(s) && used.insert(s.clone()))
            .unwrap()
    }
    fn indent(&self, start: usize) -> &str {
        let line = self.source[..start].rsplit('\n').next().unwrap_or("");
        if line.trim().is_empty() {
            line
        } else {
            ""
        }
    }

    // Interfaces preserve port, body and argument order. Only an explicit
    // `in` qualifier and control markers can disappear from a parameter.
    // A linked instance inserts statements that have no previous owner.
    fn retained_nodes(
        &self,
        next: &Context<'_>,
        inserted: Option<Range<usize>>,
    ) -> Result<Vec<(usize, usize)>> {
        let marker = |ctx: &Context<'_>, i: usize| {
            let n = ctx.n(i);
            n.kind == "comment"
                && n.parent
                    .is_some_and(|p| ctx.n(p).kind == "parameter_declaration")
                && ctx.text(i).starts_with("/*tua:control=")
        };
        let mut targets = (0..next.graph.nodes.len())
            .filter(|&i| {
                let span = &next.n(i).bytes;
                !inserted
                    .as_ref()
                    .is_some_and(|r| r.start <= span.start && span.end <= r.end)
            })
            .peekable();
        let mut mapped = vec![None; self.graph.nodes.len()];
        for (i, old) in self.graph.nodes.iter().enumerate() {
            let &j = targets.peek().ok_or(UNSAFE)?;
            if old.kind != next.n(j).kind {
                if marker(self, i)
                    || (matches!(old.kind, "type_qualifier" | "storage_qualifier")
                        && self.text(i) == "in")
                {
                    continue;
                }
                if marker(next, j) {
                    targets.next();
                }
            }
            let j = targets.next().ok_or(UNSAFE)?;
            let new = next.n(j);
            let scalar = |n: &GraphNode| n.numeric || n.kind == "bool_literal";
            if old.parent.and_then(|p| mapped[p]) != new.parent
                || (old.kind != new.kind && !(scalar(old) && scalar(new)))
            {
                return Err(UNSAFE);
            }
            mapped[i] = Some(j);
        }
        if targets.next().is_some() {
            return Err(UNSAFE);
        }
        Ok(mapped
            .into_iter()
            .enumerate()
            .filter_map(|(i, j)| j.map(|j| (i, j)))
            .collect())
    }

    fn patch(&self, edits: Vec<(Range<usize>, String)>) -> Result<ShaderPatch> {
        controls::apply(self.source, edits)
    }
}

pub(super) fn edit(
    source: &str,
    graph: &ShaderGraph,
    id: &str,
    edit: &SubgraphEdit,
) -> Result<ShaderPatch> {
    let ctx = Context::new(source, graph)?;
    let mut patch = match edit.kind.as_str() {
        "extract" => ctx.extract(edit)?,
        "custom" => ctx.custom(edit)?,
        "instance" => ctx.instance(ctx.index(id)?, edit)?,
        "detach" => ctx.detach(ctx.index(id)?, edit)?,
        "interface" => ctx.interface(ctx.index(id)?, edit)?,
        _ => return Err("Choose a supported subgraph edit."),
    };
    let mut updated = source.to_string();
    updated.replace_range(patch.bytes.clone(), &patch.new_text);
    let after = edit_graph(&updated, None)?;
    let next = Context::new(&updated, &after)?;
    next.verify_edit(edit)?;
    if matches!(edit.kind.as_str(), "interface" | "instance") {
        let inserted = (edit.kind == "instance")
            .then_some(patch.bytes.start..patch.bytes.start + patch.new_text.len());
        patch.mapped_nodes = ctx.retained_nodes(&next, inserted)?;
    }
    // Check the projected shape against the actual reparse before sending
    // correspondence to the editor. Include same-span wrappers and comments.
    if edit.kind == "detach" {
        for &(from, to) in &patch.mapped_nodes {
            let old = ctx.n(from);
            let new = after.nodes.get(to).ok_or(UNSAFE)?;
            if old.kind != new.kind || old.parent.map(|p| from - p) != new.parent.map(|p| to - p) {
                return Err(UNSAFE);
            }
        }
    }
    if edit.kind == "instance" {
        next.verify_instance(
            edit,
            patch.bytes.start..patch.bytes.start + patch.new_text.len(),
        )?;
    }
    Ok(patch)
}

#[cfg(test)]
mod tests;

impl Function {
    pub fn wire_type(&self) -> Option<&str> {
        let [input] = self.ports.as_slice() else {
            return None;
        };
        self.output
            .as_deref()
            .filter(|ty| self.helper && input.role == "input" && input.ty == *ty)
    }
}

pub(super) fn wrap_wire(
    source: &str,
    graph: &ShaderGraph,
    target: &GraphNode,
    name: &str,
) -> Result<ShaderPatch> {
    let ctx = Context::new(source, graph)?;
    let socket = target.socket.filter(|s| s.input).ok_or(CALL)?;
    let owner = graph.nodes[..socket.owner]
        .iter()
        .position(|node| {
            node.function
                .as_ref()
                .is_some_and(|f| f.name == name && f.wire_type() == Some(socket.ty))
        })
        .ok_or("Choose an earlier helper with a matching input and return type.")?;
    ctx.dependencies(owner)?;
    ctx.calls(owner)?;
    ctx.pure(ctx.index(&target.id)?)?;
    let value = &source[target.bytes.clone()];
    wires::checked_patch(source, target.bytes.clone(), format!("{name}({value})"))
}

/// Permit wiring an input inside a checked helper invocation. Never remove a
/// call with out writes, move it to another statement, or reorder siblings.
pub(super) fn input_statement(source: &str, graph: &ShaderGraph, target: &GraphNode) -> bool {
    if graph.incomplete || graph.truncated || graph.lock.is_some() {
        return false;
    }
    let ctx = Context::read(source, graph);
    let Some(socket) = target.socket else {
        return false;
    };
    let Some(stmt) = graph.nodes.iter().find(|n| {
        n.bytes.start == socket.statement
            && matches!(n.kind, "local_declaration" | "return_statement")
    }) else {
        return false;
    };
    let text = &source[stmt.bytes.clone()];
    if text.contains("&&") || text.contains("||") {
        return false;
    }
    let mut found = false;
    for node in graph
        .nodes
        .iter()
        .filter(|n| stmt.bytes.contains(&n.bytes.start))
    {
        if matches!(
            node.kind,
            "assignment_expression" | "update_expression" | "conditional_expression"
        ) {
            return false;
        }
        if node.kind == "function_call"
            && node.builtin.is_none()
            && node.parameters.is_none()
            && !super::ports::constructor(&source[node.bytes.clone()])
        {
            let Some(def) = node.callee else { return false };
            if !node.bytes.contains(&target.bytes.start)
                || target.bytes == node.bytes
                || node.socket.is_none()
                || (graph.nodes[def]
                    .function
                    .as_ref()
                    .is_none_or(|f| f.operation.is_none())
                    && ctx.dependencies(def).is_err())
            {
                return false;
            }
            if node
                .results
                .iter()
                .any(|r| source[target.bytes.clone()] == r.name)
            {
                return false;
            }
            found = true;
        }
    }
    found
}
