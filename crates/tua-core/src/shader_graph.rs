//! Source-backed projection of authored LÖVE shader syntax.
use std::{
    collections::BTreeSet,
    ops::Range,
    path::Path,
    time::{Duration, Instant},
};
use tree_sitter::{Node, ParseOptions, Parser, Tree};

use crate::{
    asset::shader_includes::expand_shader_includes_owned, shader_validation::ShaderTarget,
};

mod catalog;
mod chain;
mod controls;
mod directives;
pub use controls::{controls, ParameterEdit};
pub use directives::Lock;
mod emit;
mod expansion;
mod fragment;
pub use chain::{operation_examples, preview_chain, Chain};
pub use fragment::fragment;
mod probe;
pub use probe::{mobile_units, probe, Divides, Probe, ProbeOptions, ScreenSize, Tint, Unset};
mod sockets;
mod varyings;
pub use varyings::{
    add_vertex_stage, can_add_vertex_stage, manage_varying, pass_varying, stage_link, varyings,
    StageChanges, StageLink, VaryingEdit,
};
mod subgraph;
pub use catalog::operations;
pub use sockets::Socket;
pub use subgraph::{Parameter, ResultPort, SubgraphEdit};
mod macros;
mod palette;
mod ports;
mod recipes;
mod templates;
pub use templates::templates;
mod removal;
mod rewire;
mod transfer;
pub use transfer::{transfer_consumers, Transfer};
mod wires;
pub use palette::{Function, Operand};
pub use ports::{Builtin, Uniform};
pub use wires::Wire;

pub struct ShaderGraphProject<'a> {
    pub source_root: &'a Path,
    pub shader_path: &'a Path,
    pub targets: &'a [ShaderTarget],
    pub include_source: &'a dyn Fn(&Path) -> Option<String>,
}

impl ShaderGraphProject<'_> {
    fn expand(&self, source: &str) -> Result<String, &'static str> {
        let relative = self
            .shader_path
            .strip_prefix(self.source_root)
            .map_err(|_| "Shader include resolution requires a project source path.")?;
        let mut bytes = source.len();
        expand_shader_includes_owned(self.source_root, relative, source, |path| {
            let include = (self.include_source)(path)
                .ok_or_else(|| "Include is absent from the current project snapshot.".to_owned())?;
            bytes += include.len();
            if bytes > MAX_BYTES {
                return Err("Expanded shader exceeds the graph size limit.".into());
            }
            Ok(include)
        })
        .map(|expanded| expanded.source)
        .map_err(|_| "A shader include could not be resolved in the current project snapshot.")
    }
}

const MAX_BYTES: usize = 128 * 1024;
const MAX_NODES: usize = 6000;
const MAX_DEPTH: usize = 128;

pub struct ShaderGraph {
    /// Verified `#ifdef VERTEX` and `#ifdef PIXEL` blocks, by node index.
    pub(super) stages: Vec<usize>,
    /// The directive that keeps connections in GLSL, besides stage guards and
    /// `#pragma language`. `edit_graph` leaves these connections unresolved.
    pub lock: Option<Lock>,
    pub nodes: Vec<GraphNode>,
    pub incomplete: bool,
    pub truncated: bool,
}

pub struct GraphNode {
    pub id: String,
    pub parent: Option<usize>,
    pub kind: &'static str,
    pub bytes: Range<usize>,
    pub editable: bool,
    pub numeric: bool,
    pub expression_input: bool,
    pub macro_invocation: bool,
    /// The `#define` of a macro that always stands for one value here.
    pub constant: Option<usize>,
    /// The type of that value, on the `#define` itself.
    pub macro_type: Option<&'static str>,
    /// The inputs of a function macro that only calculates a value, on its
    /// `#define` and on each call.
    pub parameters: Option<Vec<String>>,
    /// Inside a macro argument that must not be connected.
    pub sealed: bool,
    /// A macro use that calculates a value and changes nothing.
    pub pure_macro: bool,
    pub operator: Option<String>,
    pub socket: Option<Socket>,
    pub wire: Option<Wire>,
    pub function: Option<Function>,
    pub callee: Option<usize>,
    pub parameter_index: Option<usize>,
    pub results: Vec<ResultPort>,
    pub result_source: Option<(usize, usize)>,
    pub operand: Option<Operand>,
    pub builtin: Option<Builtin>,
    pub uniform: Option<Uniform>,
    pub uniform_source: Option<usize>,
}

pub enum GraphAction<'a> {
    Subgraph(&'a SubgraphEdit),
    Parameter(&'a ParameterEdit),
    Chain(&'a Chain),
    Disconnect,
    Remove(&'a [String]),
    Clear,
    StartFragment,
    ConnectDraft {
        operation: &'a str,
        value: &'a str,
    },
    PresetImage {
        key: &'a str,
        port: &'a str,
        from: &'a str,
    },
    Template {
        mode: &'a str,
        key: &'a str,
    },
    Preset(&'a str),
    Sample {
        helper: &'a str,
        arguments: &'a str,
    },
    RenameResult(&'a str),
    Replace(&'a str),
    Reconnect(&'a str),
    Link(&'a str),
    Insert(&'a str),
    InsertWire(&'a str),
    MoveWire(&'a str),
    ReplaceOperation(&'a str),
    SwapInputs,
    Extract(&'a str),
    Unlink,
    InlineMacro,
}

pub struct ShaderPatch {
    pub bytes: Range<usize>,
    pub new_text: String,
    /// Chain node index and byte range in the replacement, before projection.
    pub draft_ranges: Vec<(usize, Range<usize>)>,
    /// Original node ID, destination syntax kind and byte range in the new helper, relative to new_text.
    pub extracted_ranges: Vec<(String, &'static str, Range<usize>)>,
    /// Corresponding node indices in the original and proposed snapshots.
    pub mapped_nodes: Vec<(usize, usize)>,
    /// Identifier and scalar edits keep every projected node in its slot.
    pub preserve_slots: bool,
}

fn parse(source: &str) -> Result<Tree, &'static str> {
    if source.len() > MAX_BYTES {
        return Err("Shader exceeds the graph size limit. Open it in the text editor.");
    }
    // LÖVE's extern qualifier has the same declaration shape as GLSL's in.
    // Keep the spelling and every byte offset in the authored source.
    let mut dialect = source.as_bytes().to_vec();
    if source.contains("define") {
        let code = directives::uncommented(source);
        let known = macros::qualifiers(&code);
        if !known.is_empty() {
            dialect = macros::replace_words(source, |word| known.get(word).copied()).into_bytes();
        }
    }
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    for (start, _) in source.match_indices("extern") {
        let end = start + 6;
        if !start.checked_sub(1).is_some_and(|i| is_word(dialect[i]))
            && !dialect.get(end).is_some_and(|byte| is_word(*byte))
        {
            dialect[start..end].copy_from_slice(b"in    ");
        }
    }
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_glsl_spec::LANGUAGE.into())
        .expect("compatible GLSL grammar");
    let deadline = Instant::now() + Duration::from_millis(150);
    let mut expired = |_: &tree_sitter::ParseState| Instant::now() >= deadline;
    parser
        .parse_with_options(
            &mut |offset, _| dialect.get(offset..).unwrap_or_default(),
            None,
            Some(ParseOptions::new().progress_callback(&mut expired)),
        )
        .ok_or("Shader analysis was interrupted.")
}

/// The graph to show and preview. Types and wires are resolved as authored,
/// also beside `#define` and other directives.
pub fn shader_graph(
    source: &str,
    project: Option<&ShaderGraphProject<'_>>,
) -> Result<ShaderGraph, &'static str> {
    resolve(source, project, true)
}

/// The graph to plan edits with: only connections proven for every
/// preprocessor configuration. Node ids match `shader_graph`.
pub fn edit_graph(
    source: &str,
    project: Option<&ShaderGraphProject<'_>>,
) -> Result<ShaderGraph, &'static str> {
    resolve(source, project, false)
}

fn resolve(
    source: &str,
    project: Option<&ShaderGraphProject<'_>>,
    show: bool,
) -> Result<ShaderGraph, &'static str> {
    let tree = parse(source)?;
    let mut graph = ShaderGraph {
        stages: Vec::new(),
        lock: None,
        nodes: Vec::new(),
        incomplete: tree.root_node().has_error(),
        truncated: false,
    };
    let includes = project
        .filter(|_| macros::has_includes(source))
        .and_then(|project| project.expand(source).ok());
    let code = directives::uncommented(includes.as_deref().unwrap_or(source));
    let definitions = macros::authored_definitions(&code);
    let mut cursor = tree.root_node().walk();
    for (index, child) in tree.root_node().named_children(&mut cursor).enumerate() {
        project_node(
            &mut graph,
            source,
            &definitions,
            child,
            None,
            &index.to_string(),
            0,
        );
    }
    let stages = wires::stages(source, &graph);
    let blocks: Vec<_> = stages.iter().map(|&i| graph.nodes[i].bytes.start).collect();
    graph.lock = directives::lock(source, &blocks);
    let readable =
        graph.lock.is_none() || show && macros::readable(&directives::uncommented(source));
    if readable {
        graph.stages = stages;
    }
    palette::annotate(&mut graph, source, readable, show);
    Ok(graph)
}

fn project_node(
    graph: &mut ShaderGraph,
    source: &str,
    definitions: &BTreeSet<&str>,
    node: Node<'_>,
    parent: Option<usize>,
    id: &str,
    depth: usize,
) {
    if depth == MAX_DEPTH || graph.nodes.len() == MAX_NODES {
        graph.truncated = true;
        return;
    }
    let mut bytes = node.byte_range();
    if bytes.is_empty() {
        return;
    }
    let kind = node.kind();
    let mut numeric = is_number(node, source) && !node.has_error();
    // The number in `#define PI 3.14 // half a turn` is an editable literal.
    if kind == "preproc_arg" && node.parent().is_some_and(|p| p.kind() == "preproc_def") {
        if let Some(value) = macros::literal(&source[bytes.clone()]) {
            bytes = bytes.start + value.start..bytes.start + value.end;
            numeric = true;
        }
    }
    let owner = node.parent();
    let expression_input = owner.is_some_and(|owner| {
        matches!(
            owner.kind(),
            "binary_expression"
                | "unary_expression"
                | "conditional_expression"
                | "argument_list"
                | "assignment_expression"
                | "parenthesized_expression"
                | "subscript_expression"
        ) && kind != "comment"
    });
    let macro_invocation = matches!(kind, "identifier" | "function_call")
        && owner.is_some_and(|owner| {
            !owner.kind().starts_with("preproc_")
                && owner.child_by_field_name("function") != Some(node)
        })
        && macros::is_invocation(source, node, definitions);
    let index = graph.nodes.len();
    graph.nodes.push(GraphNode {
        id: id.to_owned(),
        parent,
        kind,
        bytes,
        editable: kind != "comment",
        numeric,
        expression_input,
        macro_invocation,
        constant: None,
        macro_type: None,
        parameters: None,
        sealed: false,
        pure_macro: false,
        operator: node
            .child_by_field_name("operator")
            .map(|op| source[op.byte_range()].to_owned()),
        socket: None,
        wire: None,
        function: None,
        callee: None,
        parameter_index: None,
        results: Vec::new(),
        result_source: None,
        operand: None,
        builtin: None,
        uniform: None,
        uniform_source: None,
    });
    if numeric {
        return;
    }
    let mut cursor = node.walk();
    for (child_index, child) in node.named_children(&mut cursor).enumerate() {
        project_node(
            graph,
            source,
            definitions,
            child,
            Some(index),
            &format!("{id}.{child_index}"),
            depth + 1,
        );
        if graph.truncated && graph.nodes.len() == MAX_NODES {
            break;
        }
    }
}

/// The whole-number conversions desktop GLSL makes by itself, written out so
/// the shader also compiles on mobile and web. Returns the edit and the result.
pub fn portable_edit(source: &str) -> Result<(ShaderPatch, String), &'static str> {
    const NOTHING: &str =
        "Tua can't fix this shader for mobile and web. Change the line in the message.";
    let after = probe::portable(source).ok_or(NOTHING)?;
    // Whole lines, so the review shows complete statements.
    let old: Vec<_> = source.split_inclusive('\n').collect();
    let new: Vec<_> = after.split_inclusive('\n').collect();
    let same = |pair: &(&&str, &&str)| pair.0 == pair.1;
    let start: usize = old
        .iter()
        .zip(&new)
        .take_while(same)
        .map(|(line, _)| line.len())
        .sum();
    let end: usize = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(same)
        .map(|(line, _)| line.len())
        .sum();
    let patch = wires::checked_patch(
        source,
        start..source.len() - end,
        after[start..after.len() - end].to_owned(),
    )?;
    Ok((patch, after))
}

/// Gives every variable that is read before it has a value a starting value.
pub fn initialize_edit(source: &str) -> Result<ShaderPatch, &'static str> {
    let mut inserts: Vec<_> = probe::find_pitfalls(source)
        .0
        .into_iter()
        .map(|unset| unset.insert)
        .collect();
    inserts.sort();
    insert_all(source, &inserts)
        .ok_or("Every variable in this shader already has a value before it is used.")?
}

/// Multiplies the result by the color LÖVE draws with, so setColor works.
pub fn tint_edit(source: &str) -> Result<ShaderPatch, &'static str> {
    let tint = probe::find_tint(source);
    tint.and_then(|tint| insert_all(source, &tint.inserts))
        .ok_or("This shader already uses the drawing color.")?
}

/// One edit for several insertions in source order.
fn insert_all(
    source: &str,
    inserts: &[(usize, String)],
) -> Option<Result<ShaderPatch, &'static str>> {
    let ((start, _), (end, _)) = (inserts.first()?, inserts.last()?);
    let (start, end) = (*start, *end);
    let (mut text, mut from) = (String::new(), start);
    for (at, value) in inserts {
        text.push_str(&source[from..*at]);
        text.push_str(value);
        from = *at;
    }
    Some(wires::checked_patch(source, start..end, text))
}

pub fn shader_graph_edit(
    source: &str,
    id: &str,
    action: GraphAction<'_>,
    project: Option<&ShaderGraphProject<'_>>,
) -> Result<ShaderPatch, String> {
    if let GraphAction::StartFragment = action {
        if !source.trim().is_empty() {
            return Err("Start a fragment only in an empty shader.".into());
        }
        let fragment = "vec4 effect(vec4 tint, Image image, vec2 uv, vec2 screen)\n{\n    return Texel(image, uv) * tint;\n}\n";
        return shader_graph_edit(source, id, GraphAction::Preset(fragment), project);
    }
    if let GraphAction::Clear = action {
        return Ok(wires::checked_patch(
            source,
            0..source.len(),
            String::new(),
        )?);
    }
    // A template can initialize an empty document. It has no target node.
    if let GraphAction::Preset(text) = action {
        if text.trim().is_empty() || text.len() > MAX_BYTES || text.contains('\r') {
            return Err("Expected a nonempty LF shader template.".into());
        }
        let new_text = if source.contains("\r\n") {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        };
        return Ok(wires::checked_patch(source, 0..source.len(), new_text)?);
    }
    if let GraphAction::Template { mode, key } = action {
        return Ok(templates::edit(source, id, mode, key, project)?);
    }
    // Text the author wrote, and expansions compared token by token.
    let authored = match &action {
        GraphAction::Replace(_) | GraphAction::InlineMacro => true,
        GraphAction::Parameter(edit) => edit.kind == "set",
        _ => false,
    };
    let graph = edit_graph(source, project)?;
    let patch = plan_edit(source, &graph, id, action, project)?;
    if !authored {
        directives::verify(source, &patch)?;
    }
    Ok(patch)
}

fn plan_edit(
    source: &str,
    graph: &ShaderGraph,
    id: &str,
    action: GraphAction<'_>,
    project: Option<&ShaderGraphProject<'_>>,
) -> Result<ShaderPatch, &'static str> {
    if let GraphAction::Subgraph(edit) = action {
        return subgraph::edit(source, graph, id, edit);
    }
    if let GraphAction::Parameter(edit) = action {
        let mut patch = controls::edit(source, graph, id, edit)?;
        patch.preserve_slots = matches!(edit.kind.as_str(), "set" | "rename");
        return Ok(patch);
    }
    if let GraphAction::Remove(ids) = action {
        return removal::remove(source, graph, ids, false);
    }
    let node = graph
        .nodes
        .iter()
        .find(|node| node.id == id)
        .ok_or("The selected shader node has changed.")?;
    let new_text = match action {
        GraphAction::PresetImage { key, port, from } => {
            return templates::instance(source, graph, id, key, Some((port, from)))
        }
        GraphAction::RenameResult(name) => {
            let mut patch = controls::rename_result(source, graph, node, name)?;
            patch.preserve_slots = true;
            return Ok(patch);
        }
        GraphAction::Chain(chain) => return chain::connect(source, graph, node, chain),
        GraphAction::Disconnect => return removal::remove(source, graph, &[id.to_owned()], true),
        GraphAction::Subgraph(_) | GraphAction::Remove(_) | GraphAction::Parameter(_) => {
            unreachable!()
        }
        GraphAction::Template { .. }
        | GraphAction::Preset(_)
        | GraphAction::Clear
        | GraphAction::StartFragment => {
            unreachable!("handled before node lookup")
        }
        GraphAction::ConnectDraft { operation, value } => {
            return palette::connect_draft(source, graph, node, operation, value);
        }
        GraphAction::InlineMacro if node.macro_invocation && !graph.incomplete => {
            macros::inline(source, node.bytes.clone(), project)?
        }
        GraphAction::InlineMacro => {
            return Err("No provably equivalent macro expansion is available here.")
        }
        GraphAction::Replace(text) if node.editable => {
            if text.len() > MAX_BYTES || source.len() - node.bytes.len() + text.len() > MAX_BYTES {
                return Err("Edited shader exceeds the graph size limit.");
            }
            if node.numeric {
                verify_number(source, node, text)?
            } else {
                if node.kind == "bool_literal" && !matches!(text, "true" | "false") {
                    return Err("Choose true or false for this input.");
                }
                text.to_owned()
            }
        }
        GraphAction::Replace(_) => {
            return Err("Edit the enclosing source block for this expression.")
        }
        GraphAction::Sample { helper, arguments } => {
            return palette::sample(source, graph, node, helper, arguments)
        }
        GraphAction::Insert(item) => return palette::insert(source, graph, node, item),
        GraphAction::InsertWire(item) => return chain::insert_on_wire(source, graph, node, item),
        GraphAction::SwapInputs => return rewire::swap(source, graph, node),
        GraphAction::ReplaceOperation(to) => return rewire::replace(source, graph, node, to),
        GraphAction::MoveWire(from) => return chain::move_on_wire(source, graph, node, from),
        GraphAction::Extract(name) => return palette::extract(source, graph, node, name),
        GraphAction::Link(from) => return wires::link(source, graph, node, from),
        GraphAction::Unlink => return wires::unlink(source, graph, node),
        GraphAction::Reconnect(from) => {
            let from = graph
                .nodes
                .iter()
                .find(|candidate| candidate.id == from && candidate.numeric)
                .filter(|candidate| candidate.id != id)
                .ok_or("Choose another numeric literal to reconnect.")?;
            if !node.numeric || !node.expression_input || graph.incomplete {
                return Err("This input requires a source edit.");
            }
            let text = &source[from.bytes.clone()];
            verify_number(source, node, text)?
        }
    };
    Ok(ShaderPatch {
        bytes: node.bytes.clone(),
        draft_ranges: Vec::new(),
        extracted_ranges: Vec::new(),
        mapped_nodes: Vec::new(),
        preserve_slots: node.numeric || node.kind == "bool_literal",
        new_text,
    })
}

fn is_number(node: Node<'_>, source: &str) -> bool {
    node.kind() == "number_literal"
        || (node.kind() == "unary_expression"
            && node.child_by_field_name("argument").is_some_and(|value| {
                value.kind() == "number_literal"
                    && &source[node.start_byte()..value.start_byte()] == "-"
            }))
}

// Keep a negative literal separate from a preceding minus token. Only
// add whitespace when direct substitution would create a decrement.
fn literal_text(source: &str, start: usize, value: &str) -> String {
    if value.starts_with('-') && source[..start].ends_with('-') {
        format!(" {value}")
    } else {
        value.to_owned()
    }
}

fn verify_number(source: &str, node: &GraphNode, text: &str) -> Result<String, &'static str> {
    if text.is_empty()
        || text.len() > 128
        || !text
            .as_bytes()
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'+' | b'-'))
    {
        return Err("Enter one GLSL numeric literal.");
    }
    if node
        .wire
        .as_ref()
        .is_some_and(|wire| wire.name.is_some() && wires::scalar(text) != Some(wire.scalar))
    {
        return Err("Keep the constant’s scalar type. Use a decimal point for float values.");
    }
    let replacement = literal_text(source, node.bytes.start, text);
    if source.len() - node.bytes.len() + replacement.len() > MAX_BYTES {
        return Err("Edited shader exceeds the graph size limit.");
    }
    let mut edited = source.to_owned();
    edited.replace_range(node.bytes.clone(), &replacement);
    let parsed = parse(&edited)?;
    let end = node.bytes.start + replacement.len();
    let range = end - text.len()..end;
    let valid = parsed
        .root_node()
        .named_descendant_for_byte_range(range.start, range.end)
        .is_some_and(|replacement| {
            is_number(replacement, &edited)
                && replacement.byte_range() == range
                && !replacement.has_error()
        });
    valid
        .then_some(replacement)
        .ok_or("Enter one GLSL numeric literal.")
}

#[cfg(test)]
mod tests {
    use super::{GraphAction, ShaderPatch};

    fn shader_graph(source: &str) -> Result<super::ShaderGraph, &'static str> {
        super::shader_graph(source, None)
    }

    fn shader_graph_edit(
        source: &str,
        id: &str,
        action: GraphAction<'_>,
    ) -> Result<ShaderPatch, String> {
        super::shader_graph_edit(source, id, action, None)
    }

    const WAVE: &str = include_str!("../../../examples/features/src/assets/wave.glsl");

    fn apply(source: &str, patch: ShaderPatch) -> String {
        let mut result = source.to_owned();
        result.replace_range(patch.bytes, &patch.new_text);
        result
    }

    #[test]
    fn scalar_controls_and_local_renames_retain_slots_but_freeform_edits_do_not() {
        let source = "float f(float x){float gain = x * 0.5; return sin(gain);}";
        let graph = shader_graph(source).unwrap();
        let node = |text: &str| {
            graph
                .nodes
                .iter()
                .find(|n| &source[n.bytes.clone()] == text)
                .unwrap()
        };
        let value = super::ParameterEdit {
            kind: "set".into(),
            name: String::new(),
            ty: "float".into(),
            values: vec![Some("-0.75".into())],
        };
        let edit = |text: &str, action| shader_graph_edit(source, &node(text).id, action).unwrap();
        for patch in [
            edit("0.5", GraphAction::Parameter(&value)),
            edit("x * 0.5", GraphAction::RenameResult("scale")),
        ] {
            assert!(patch.preserve_slots);
            let updated = shader_graph(&apply(source, patch)).unwrap();
            assert!(graph
                .nodes
                .iter()
                .map(|n| n.parent)
                .eq(updated.nodes.iter().map(|n| n.parent)));
        }
        assert!(!edit("sin(gain)", GraphAction::Replace("gain")).preserve_slots);
    }

    const TUNED: &str = "#define PI 3.14159\n#define SAT(v) clamp(v, 0.0, 1.0)\n\n#ifdef VERTEX // bend\nextern number amount;\nfloat grow(float x)\n{\n    return x * amount;\n}\n\nvec4 position(mat4 transform, vec4 pos)\n{\n    pos.x += grow(pos.y);\n    return transform * pos;\n}\n#endif\n\n#ifdef PIXEL\nvec4 effect(vec4 color, Image tex, vec2 uv, vec2 screen)\n{\n    float wave = uv.x * PI;\n    vec3 tint = SAT(vec3(wave));\n#ifdef GLOW\n    tint += 0.1;\n#endif\n    return vec4(tint, 1.0) * color;\n}\n#endif\n";

    #[test]
    fn other_directives_keep_stages_and_types_readable() {
        let graph = shader_graph(TUNED).unwrap();
        assert!(graph.lock.is_none() && graph.stages.len() == 2);
        let names: Vec<_> = graph
            .nodes
            .iter()
            .filter_map(|n| n.function.as_ref().map(|f| f.name.as_str()))
            .collect();
        assert_eq!(names, ["grow", "position", "effect"]);
        let ty = |label: &str| {
            let node = graph
                .nodes
                .iter()
                .find(|n| &TUNED[n.bytes.clone()] == label && n.kind != "type")
                .unwrap_or_else(|| panic!("{label}"));
            node.socket.map(|s| (s.ty, s.stage))
        };
        assert_eq!(ty("uv.x * PI"), Some(("float", "pixel")));
        // A function macro takes the type its declaration requires.
        assert_eq!(ty("SAT(vec3(wave))"), Some(("vec3", "pixel")));
        assert_eq!(ty("vec4(tint, 1.0) * color"), Some(("vec4", "pixel")));
        assert_eq!(ty("transform * pos"), Some(("vec4", "vertex")));
        // The conditional assignment means a later read is not the initializer.
        let read = graph
            .nodes
            .iter()
            .rfind(|n| &TUNED[n.bytes.clone()] == "tint" && n.socket.is_some())
            .unwrap();
        assert_eq!(read.socket.unwrap().flow, None);
    }

    #[test]
    fn redefined_stages_types_and_includes_stay_unread() {
        for line in [
            "#define VERTEX",
            "#undef PIXEL",
            "#define vec4 half4",
            "#include \"a.glsl\"",
        ] {
            let source = format!("{line}\n{TUNED}");
            let graph = shader_graph(&source).unwrap();
            assert!(graph.stages.is_empty(), "{line}");
            assert!(graph.nodes.iter().all(|n| n.socket.is_none()), "{line}");
        }
    }

    #[test]
    fn other_directives_never_enable_a_connection_edit() {
        let source = format!("#line 7\n{TUNED}");
        let shown = shader_graph(&source).unwrap();
        let planned = super::edit_graph(&source, None).unwrap();
        // Same nodes, so ids from the canvas address the same source.
        assert!(shown
            .nodes
            .iter()
            .map(|n| (&n.id, &n.bytes))
            .eq(planned.nodes.iter().map(|n| (&n.id, &n.bytes))));
        assert!(planned.nodes.iter().all(|n| n.socket.is_none()));
        let edit = |id: &str, action| shader_graph_edit(&source, id, action);
        for node in &shown.nodes {
            for other in shown.nodes.iter().filter(|n| n.socket.is_some()).take(12) {
                assert!(edit(&node.id, GraphAction::Link(&other.id)).is_err());
                assert!(edit(&node.id, GraphAction::MoveWire(&other.id)).is_err());
            }
            let ids = [node.id.clone()];
            assert!(shader_graph_edit(&source, &node.id, GraphAction::Remove(&ids)).is_err());
            assert!(edit(&node.id, GraphAction::Disconnect).is_err());
            assert!(edit(&node.id, GraphAction::SwapInputs).is_err());
            assert!(edit(&node.id, GraphAction::RenameResult("other")).is_err());
            assert!(edit(&node.id, GraphAction::Extract("part")).is_err());
        }
        // Editing a number still works.
        let number = shown
            .nodes
            .iter()
            .find(|n| n.numeric && &source[n.bytes.clone()] == "0.1")
            .unwrap();
        let patch = edit(&number.id, GraphAction::Replace("0.2")).unwrap();
        assert_eq!(apply(&source, patch), source.replace("0.1", "0.2"));
    }

    #[test]
    fn negative_replacements_do_not_form_decrement_tokens() {
        for (before, after) in [
            ("uv.x-0.5", "uv.x- -0.7"),
            ("uv.x - 0.5", "uv.x - -0.7"),
            ("uv.x-/*keep*/0.5", "uv.x-/*keep*/-0.7"),
            ("uv.x/*keep*/-0.5", "uv.x/*keep*/- -0.7"),
            ("uv.x/0.5", "uv.x/-0.7"),
        ] {
            let source = format!("float f(vec2 uv){{ return {before}; }} // 0.5");
            let g = shader_graph(&source).unwrap();
            let target = g
                .nodes
                .iter()
                .find(|n| n.numeric && &source[n.bytes.clone()] == "0.5")
                .unwrap();
            let patch =
                shader_graph_edit(&source, &target.id, GraphAction::Replace("-0.7")).unwrap();
            assert_eq!(patch.bytes, target.bytes);
            assert_eq!(apply(&source, patch), source.replace(before, after));
            assert!(
                shader_graph_edit(&source, &target.id, GraphAction::Replace("-0.7+0.1")).is_err()
            );
        }
    }

    #[test]
    fn draft_connection_only_replaces_a_proven_float_literal() {
        let wave = WAVE
            .replace("0.01;", "/* keep */ 0.01;")
            .replace('\n', "\r\n");
        let graph = shader_graph(&wave).unwrap();
        let target = graph
            .nodes
            .iter()
            .find(|n| &wave[n.bytes.clone()] == "0.01")
            .unwrap();
        let patch = |operation, value| {
            shader_graph_edit(
                &wave,
                &target.id,
                GraphAction::ConnectDraft { operation, value },
            )
        };
        for (operation, value, expected) in [
            ("sin", "0.5", "sin(0.5)"),
            ("cos", "-0.5", "cos(-0.5)"),
            ("float", "1.0", "1.0"),
        ] {
            let edit = patch(operation, value).unwrap();
            assert_eq!(edit.bytes, target.bytes);
            assert_eq!(apply(&wave, edit), wave.replace("0.01", expected));
        }
        for invalid in ["", "0", "1+2", "1.0);discard;(", "1e500", "NaN", "0xff"] {
            assert!(patch("sin", invalid).is_err(), "{invalid}");
        }
        assert!(patch("arbitrary", "1.0").is_err());
        let action = || GraphAction::ConnectDraft {
            operation: "sin",
            value: "0.5",
        };
        assert!(shader_graph_edit(&wave, &graph.nodes[0].id, action()).is_err());
        assert!(shader_graph_edit(&format!("{wave}("), &target.id, action()).is_err());
        assert!(shader_graph_edit(&wave.replace("0.01", "1"), &target.id, action()).is_err());
        assert_eq!(
            apply(
                &wave,
                shader_graph_edit(&wave, "", GraphAction::Clear).unwrap()
            ),
            ""
        );
    }

    #[test]
    fn presets_are_one_checked_document_edit() {
        let template = "float wave(float strength, float speed) {return strength * speed;}\n";
        for source in ["", "// incomplete\r\nvoid f("] {
            let patch = shader_graph_edit(source, "", GraphAction::Preset(template)).unwrap();
            assert_eq!(patch.bytes, 0..source.len());
            assert_eq!(patch.new_text.contains('\r'), !source.is_empty());
            let graph = shader_graph(&patch.new_text).unwrap();
            let def = graph.nodes[0].function.as_ref().unwrap();
            assert_eq!(def.inputs, ["strength", "speed"]);
            assert_eq!(def.input_types, ["float", "float"]);
            assert_eq!(def.output.as_deref(), Some("float"));
            assert!(!def.reusable);
        }
        assert!(shader_graph_edit("", "", GraphAction::Preset("void f(")).is_err());
    }

    #[test]
    fn wave_round_trips_only_the_authored_numeric_span() {
        let wave = WAVE.replace('\n', "\r\n");
        let graph = shader_graph(&wave).unwrap();
        assert!(!graph.incomplete);
        let amplitude = graph
            .nodes
            .iter()
            .find(|node| wave[node.bytes.clone()] == *"0.01")
            .unwrap();
        assert!(amplitude.numeric && amplitude.expression_input);
        let patch = shader_graph_edit(&wave, &amplitude.id, GraphAction::Replace("0.02")).unwrap();
        assert_eq!(&wave[patch.bytes.clone()], "0.01");
        assert_eq!(apply(&wave, patch), wave.replace("0.01", "0.02"));

        let from = graph
            .nodes
            .iter()
            .find(|node| wave[node.bytes.clone()] == *"20.0")
            .unwrap();
        let patch =
            shader_graph_edit(&wave, &amplitude.id, GraphAction::Reconnect(&from.id)).unwrap();
        assert_eq!(apply(&wave, patch), wave.replace("0.01", "20.0"));
        assert!(shader_graph_edit(&wave, &amplitude.id, GraphAction::Replace("1+2")).is_err());
    }

    #[test]
    fn partial_shader_keeps_recoverable_nodes_and_refuses_structural_edits() {
        let broken = WAVE.replace("uv.x +=", "uv.x += (");
        let graph = shader_graph(&broken).unwrap();
        assert!(graph.incomplete);
        assert!(graph
            .nodes
            .iter()
            .any(|node| node.kind == "return_statement"));
        let amplitude = graph
            .nodes
            .iter()
            .find(|node| broken[node.bytes.clone()] == *"0.01")
            .unwrap();
        let from = graph
            .nodes
            .iter()
            .find(|node| broken[node.bytes.clone()] == *"20.0")
            .unwrap();
        assert!(
            shader_graph_edit(&broken, &amplitude.id, GraphAction::Reconnect(&from.id)).is_err()
        );
    }

    #[test]
    fn projects_full_bodies_and_unpreprocessed_source() {
        let source = r#"#pragma language glsl3
#include "tone.glsl"
float helper(float inputValue) {
    if (inputValue == 0.0) return 0.0;
    for (int i = 0; i < 2; ++i) {
        float localValue = inputValue;
        switch (i) {
            case 1: inputValue += localValue; break;
            default: continue;
        }
    }
    return inputValue;
}
vec4 position(mat4 transform, vec4 p) { return transform * p; }
vec4 effect(vec4 c, Image t, vec2 uv, vec2 p) {
#if defined(PIXEL)
#if defined(GL_ES)
    return c * helper(0.25);
#else
    // Authored comment
    return c * helper(0.5);
#endif
#else
    discard;
#endif
    return c;
}
"#;
        let graph = shader_graph(source).unwrap();
        let snippets: Vec<_> = graph
            .nodes
            .iter()
            .map(|node| &source[node.bytes.clone()])
            .collect();
        assert_eq!(
            graph
                .nodes
                .iter()
                .filter(|node| node.kind == "function_definition")
                .count(),
            3
        );
        for snippet in [
            "#include \"tone.glsl\"\n",
            "return c * helper(0.25);",
            "return c * helper(0.5);",
            "// Authored comment",
            "continue;",
            "discard;",
        ] {
            assert!(
                snippets
                    .iter()
                    .any(|candidate| candidate.trim_end() == snippet.trim_end()),
                "{snippet}"
            );
        }
        let literal = graph
            .nodes
            .iter()
            .find(|node| source[node.bytes.clone()] == *"0.5")
            .unwrap();
        let patch = shader_graph_edit(source, &literal.id, GraphAction::Replace("0.75")).unwrap();
        assert_eq!(apply(source, patch), source.replace("0.5", "0.75"));
    }

    #[test]
    fn inline_macro_proves_one_invocation_and_refuses_uncertain_definitions() {
        let source = "#define WAVE_GAIN(x) ((x) * 0.01)\n".to_owned()
            + &WAVE.replace(
                "sin(uv.y * 20.0 + time) * 0.01",
                "WAVE_GAIN(sin(uv.y * 20.0 + time))",
            );
        let invocation = |source: &str| {
            shader_graph(source)
                .unwrap()
                .nodes
                .into_iter()
                .find(|node| {
                    node.macro_invocation && source[node.bytes.clone()].starts_with("WAVE_GAIN(sin")
                })
                .unwrap()
                .id
        };
        let patch =
            shader_graph_edit(&source, &invocation(&source), GraphAction::InlineMacro).unwrap();
        assert_eq!(
            &source[patch.bytes.clone()],
            "WAVE_GAIN(sin(uv.y * 20.0 + time))"
        );
        assert!(patch.new_text.contains("0.01"));
        let inlined = apply(&source, patch);
        assert!(inlined.starts_with("#define WAVE_GAIN(x) ((x) * 0.01)\n"));
        assert!(!shader_graph(&inlined).unwrap().incomplete);

        for uncertain in [
            source.replace("0.01", "__LINE__"),
            source.replace("#define WAVE_GAIN(x) ((x) * 0.01)\n",
                "#ifdef GL_ES\n#define WAVE_GAIN(x) 0.02\n#else\n#define WAVE_GAIN(x) 0.01\n#endif\n"),
            format!("#include \"unknown.glsl\"\n{source}"),
        ] {
            assert!(shader_graph_edit(&uncertain, &invocation(&uncertain), GraphAction::InlineMacro).is_err());
        }
    }
    #[test]
    fn macro_proof_uses_resolved_includes_and_enumerates_love_stages() {
        use crate::shader_validation::ShaderTarget;
        use std::path::Path;

        let source = "#include \"gain.glsl\"\nvec4 position(mat4 m, vec4 p) { return m * p; }\n"
            .to_owned()
            + &WAVE
                .replace(
                    "sin(uv.y * 20.0 + time) * 0.01",
                    "WAVE_GAIN(sin(uv.y * 20.0 + time))",
                )
                .replace("    uv.x +=", "#ifdef PIXEL\n    uv.x +=")
                .replace("    return Texel", "#endif\n    return Texel");
        let include = "#define WAVE_GAIN(x) ((x) * 0.01)\n";
        let project = super::ShaderGraphProject {
            source_root: Path::new("/src"),
            shader_path: Path::new("/src/wave.glsl"),
            targets: &[ShaderTarget::Desktop, ShaderTarget::Gles],
            include_source: &|path| {
                (path == Path::new("/src/gain.glsl")).then(|| include.to_owned())
            },
        };
        let graph = super::shader_graph(&source, Some(&project)).unwrap();
        let node = graph
            .nodes
            .iter()
            .find(|node| node.macro_invocation)
            .unwrap();
        let patch =
            super::shader_graph_edit(&source, &node.id, GraphAction::InlineMacro, Some(&project))
                .unwrap();
        assert!(patch.new_text.contains("0.01"));
        assert!(apply(&source, patch).starts_with("#include \"gain.glsl\"\n"));
    }
}

#[cfg(test)]
mod chain_tests;
