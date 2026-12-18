//! Safe edits on an existing authored varying: rename, change producer,
//! replace one pixel read, reuse for another consumer, or remove when unused.
//! Every edit preserves comments, line endings, unrelated reads and ambiguous code.
use super::super::{controls, parse, sockets, wires, ShaderGraph, ShaderPatch};
use super::{link, varyings, Varying};
use serde::Deserialize;
use std::ops::Range;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum VaryingEdit {
    Rename {
        varying: String,
        name: String,
    },
    ChangeProducer {
        varying: String,
        from: String,
    },
    ReplaceRead {
        varying: String,
        read: String,
        text: String,
    },
    Reuse {
        varying: String,
        input: String,
    },
    Remove {
        varying: String,
    },
}

const UNCERTAIN: &str =
    "This varying has conditional, hand-written or ambiguous references. Edit it in GLSL.";
const ENGINE: &str = "LÖVE provides this varying. It cannot be renamed or removed.";
const STILL_READ: &str =
    "Pixel reads still use this varying. Replace or remove each read before removing it.";
const SHADOWED: &str = "A local binding shadows this varying at the destination.";
const TYPE: &str = "Choose a float, vec2, vec3 or vec4 vertex value and a matching pixel input.";
const EXPRESSION: &str = "Enter a single valid GLSL expression matching the varying type.";
const EXACT: &str =
    "Enter a float literal, a constructor or a visible name of exactly the varying type.";

fn owned<'a>(
    source: &str,
    graph: &ShaderGraph,
    rows: &'a [Varying],
    name: &str,
) -> Result<(&'a Varying, &'static str), &'static str> {
    if graph.incomplete
        || graph.truncated
        || (!graph.stage_guards && !wires::simple_directives(source))
    {
        return Err(UNCERTAIN);
    }
    let row = rows
        .iter()
        .find(|r| r.name == name)
        .ok_or("The varying no longer exists in this shader.")?;
    if row.engine {
        return Err(ENGINE);
    }
    if row.conditional
        || row.declarations.len() != 1
        || row.types.len() != 1
        || !row.unresolved.is_empty()
    {
        return Err(UNCERTAIN);
    }
    let ty = row
        .types
        .first()
        .and_then(|t| sockets::ty(t))
        .ok_or(UNCERTAIN)?;
    Ok((row, ty))
}

fn apply_edits(
    source: &str,
    mut edits: Vec<(Range<usize>, String)>,
) -> Result<ShaderPatch, &'static str> {
    if edits.is_empty() {
        return Err(UNCERTAIN);
    }
    edits.sort_by_key(|(range, _)| range.start);
    for pair in edits.windows(2) {
        if pair[0].0.end > pair[1].0.start {
            return Err(UNCERTAIN);
        }
    }
    let start = edits[0].0.start;
    let end = edits.last().unwrap().0.end;
    let bytes = start..end;
    let mut text = source[bytes.clone()].to_owned();
    for (range, replacement) in edits.into_iter().rev() {
        text.replace_range(range.start - start..range.end - start, &replacement);
    }
    wires::checked_patch(source, bytes, text)
}

fn standalone_declaration(
    source: &str,
    graph: &ShaderGraph,
    decl_id: usize,
) -> Option<Range<usize>> {
    let mut node = decl_id;
    while let Some(parent) = graph.nodes[node].parent {
        if graph.nodes[parent].kind == "preproc_ifdef" {
            break;
        }
        node = parent;
    }
    let decl = &graph.nodes[node];
    if decl.kind != "declaration" {
        return None;
    }
    let raw = &source[decl.bytes.clone()];
    if raw.contains(',') || !raw.trim_end().ends_with(';') {
        return None;
    }
    Some(decl.bytes.clone())
}

fn standalone_write(
    source: &str,
    graph: &ShaderGraph,
    write_id: usize,
) -> Option<(Range<usize>, usize, usize)> {
    let nodes = &graph.nodes;
    let assign = nodes[write_id]
        .parent
        .filter(|&p| nodes[p].kind == "assignment_expression")?;
    let stmt = nodes[assign]
        .parent
        .filter(|&p| nodes[p].kind == "expression_statement")?;
    let children: Vec<_> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.parent == Some(assign) && n.kind != "comment")
        .map(|(i, _)| i)
        .collect();
    let [lhs, op, rhs] = children.as_slice() else {
        return None;
    };
    if *lhs != write_id || &source[nodes[*op].bytes.clone()] != "=" {
        return None;
    }
    if !source[nodes[stmt].bytes.clone()].trim_end().ends_with(';') {
        return None;
    }
    Some((nodes[stmt].bytes.clone(), assign, *rhs))
}

/// Remove a full line span (including its leading horizontal whitespace and
/// trailing newline) only when no other code shares the line. Otherwise remove
/// just the statement bytes so inline comments and sibling tokens stay intact.
fn removal_range(source: &str, range: Range<usize>) -> Range<usize> {
    let bytes = source.as_bytes();
    let mut start = range.start;
    while start > 0 && matches!(bytes[start - 1], b' ' | b'\t') {
        start -= 1;
    }
    let line_start = start == 0 || bytes[start - 1] == b'\n';
    let mut end = range.end;
    while end < bytes.len() && matches!(bytes[end], b' ' | b'\t') {
        end += 1;
    }
    let line_end = if end == bytes.len() {
        true
    } else if bytes[end] == b'\r' && bytes.get(end + 1) == Some(&b'\n') {
        end += 2;
        true
    } else if bytes[end] == b'\n' {
        end += 1;
        true
    } else {
        false
    };
    if line_start && line_end {
        start..end
    } else {
        range
    }
}

fn is_scope(kind: &str) -> bool {
    matches!(
        kind,
        "function_definition" | "compound_statement" | "for_statement"
    )
}

/// The declaration that `name` resolves to at byte `site`: the latest
/// parameter or local in an enclosing scope, else a top-level declaration.
/// Returns the declarator or parameter node and whether it is global.
fn binding(source: &str, graph: &ShaderGraph, site: usize, name: &str) -> Option<(usize, bool)> {
    let nodes = &graph.nodes;
    let mut best: Option<(usize, bool)> = None;
    for (i, n) in nodes.iter().enumerate() {
        if n.kind != "identifier" || n.bytes.start >= site || &source[n.bytes.clone()] != name {
            continue;
        }
        let Some(parent) = n.parent else { continue };
        if !matches!(nodes[parent].kind, "declarator" | "parameter_declaration") {
            continue;
        }
        let first = nodes
            .iter()
            .position(|c| c.parent == Some(parent) && c.kind == "identifier");
        if first != Some(i) {
            continue;
        }
        let mut scope = nodes[parent].parent;
        while let Some(s) = scope.filter(|&s| !is_scope(nodes[s].kind)) {
            scope = nodes[s].parent;
        }
        let global = scope.is_none();
        if scope.is_some_and(|s| !nodes[s].bytes.contains(&site)) {
            continue;
        }
        let later = best
            .is_none_or(|(b, g)| g && !global || nodes[b].bytes.start < nodes[parent].bytes.start);
        if later {
            best = Some((parent, global));
        }
    }
    best
}

fn is_shadowed_at(source: &str, graph: &ShaderGraph, target: usize, name: &str) -> bool {
    binding(source, graph, graph.nodes[target].bytes.start, name).is_some_and(|(_, global)| !global)
}

/// Declared type of a declarator or parameter, including later declarators in
/// a list such as `vec2 a = uv, b;`.
fn declared_type(source: &str, graph: &ShaderGraph, declaration: usize) -> Option<&'static str> {
    let nodes = &graph.nodes;
    let child = |of: usize, kind: &str| {
        nodes
            .iter()
            .position(|c| c.parent == Some(of) && c.kind == kind)
    };
    let spec = if nodes[declaration].kind == "parameter_declaration" {
        child(declaration, "type_specifier")?
    } else {
        let owner = match child(declaration, "type") {
            Some(_) => declaration,
            None => {
                let list = nodes[declaration].parent?;
                child(list, "declarator")?
            }
        };
        child(child(owner, "type")?, "type_specifier")?
    };
    sockets::ty(&source[nodes[spec].bytes.clone()])
}

/// Exact type of a simple pixel value: a float literal, a vector constructor,
/// or a visible name with an optional swizzle. Anything else is unknown, so
/// the caller refuses it rather than risk an implicit cast.
fn simple_type(source: &str, graph: &ShaderGraph, node: usize) -> Option<&'static str> {
    let nodes = &graph.nodes;
    let n = &nodes[node];
    let text = &source[n.bytes.clone()];
    let children = |of: usize| {
        nodes
            .iter()
            .enumerate()
            .filter(move |(_, c)| c.parent == Some(of) && c.kind != "comment")
            .map(|(i, _)| i)
    };
    match n.kind {
        "number_literal" => (wires::scalar(text) == Some("float")).then_some("float"),
        "function_call" => {
            let callee = children(node).next()?;
            let name = &source[nodes[callee].bytes.clone()];
            matches!(name, "float" | "vec2" | "vec3" | "vec4")
                .then(|| sockets::ty(name))
                .flatten()
        }
        "identifier" => {
            let (declaration, _) = binding(source, graph, n.bytes.start, text)?;
            declared_type(source, graph, declaration)
        }
        "field_expression" => {
            let [base, field] = children(node).collect::<Vec<_>>()[..] else {
                return None;
            };
            if nodes[base].kind != "identifier" || nodes[field].kind != "field_identifier" {
                return None;
            }
            let width = match simple_type(source, graph, base)? {
                "vec2" => 2,
                "vec3" => 3,
                "vec4" => 4,
                _ => return None,
            };
            let swizzle = &source[nodes[field].bytes.clone()];
            let valid = (1..=4).contains(&swizzle.len())
                && ["xyzw", "rgba", "stpq"]
                    .iter()
                    .any(|set| swizzle.chars().all(|c| set[..width].contains(c)));
            valid.then(|| ["float", "vec2", "vec3", "vec4"][swizzle.len() - 1])
        }
        _ => None,
    }
}

fn pure_expression(source: &str, graph: &ShaderGraph, root: usize) -> bool {
    let nodes = &graph.nodes;
    let range = &nodes[root].bytes;
    let mut stack = vec![root];
    while let Some(i) = stack.pop() {
        let n = &nodes[i];
        if n.bytes.start < range.start || n.bytes.end > range.end {
            continue;
        }
        match n.kind {
            "assignment_expression"
            | "update_expression"
            | "ERROR"
            | "preproc_ifdef"
            | "preproc_if"
            | "preproc_else"
            | "preproc_elif" => return false,
            "function_call" => {
                let Some(callee) = nodes
                    .iter()
                    .find(|c| c.parent == Some(i) && c.kind != "comment")
                else {
                    return false;
                };
                let name = &source[callee.bytes.clone()];
                if !matches!(
                    name,
                    "float"
                        | "vec2"
                        | "vec3"
                        | "vec4"
                        | "sin"
                        | "cos"
                        | "tan"
                        | "abs"
                        | "min"
                        | "max"
                        | "clamp"
                        | "mix"
                        | "floor"
                        | "ceil"
                        | "fract"
                        | "sqrt"
                        | "pow"
                        | "mod"
                        | "normalize"
                        | "length"
                        | "distance"
                        | "dot"
                        | "cross"
                        | "step"
                        | "smoothstep"
                ) {
                    return false;
                }
            }
            _ => {}
        }
        for (j, child) in nodes.iter().enumerate() {
            if child.parent == Some(i) && child.kind != "comment" {
                stack.push(j);
            }
        }
    }
    true
}

pub fn manage_varying(
    source: &str,
    graph: &ShaderGraph,
    edit: &VaryingEdit,
) -> Result<(ShaderPatch, link::StageChanges), &'static str> {
    let rows = varyings(source, graph);
    match edit {
        VaryingEdit::Rename { varying, name } => {
            let (row, ty) = owned(source, graph, &rows, varying)?;
            if name == varying {
                return Err("Choose a different varying name.");
            }
            controls::check_result_name(graph, name)?;
            controls::check_name(source, graph, name)?;
            let mut edits = Vec::new();
            for &i in row.declarations.iter().chain(&row.writes).chain(&row.reads) {
                edits.push((graph.nodes[i].bytes.clone(), name.clone()));
            }
            let changes = link::StageChanges {
                declaration: format!("varying {ty} {varying}; → varying {ty} {name};"),
                assignment: format!("{} write(s): {varying} → {name}", row.writes.len()),
                before: format!("{} read(s): {varying}", row.reads.len()),
                after: format!("{} read(s): {name}", row.reads.len()),
            };
            Ok((apply_edits(source, edits)?, changes))
        }
        VaryingEdit::ChangeProducer { varying, from } => {
            let (row, ty) = owned(source, graph, &rows, varying)?;
            if row.route.is_none() || row.writes.len() != 1 {
                return Err(UNCERTAIN);
            }
            let (stmt_range, _, rhs) =
                standalone_write(source, graph, row.writes[0]).ok_or(UNCERTAIN)?;
            let info = link::analyze(source, graph)?;
            let value = info
                .sources
                .iter()
                .find(|v| v.expression == *from && v.ty == ty)
                .ok_or(TYPE)?;
            let rhs_bytes = graph.nodes[rhs].bytes.clone();
            let old_expr = source[rhs_bytes.clone()].to_owned();
            if old_expr == *from {
                return Err("Choose a different vertex value.");
            }
            // Ensure the new producer is defined before the existing write site.
            if let Some(src_node) = value.node {
                let is_param = graph.nodes[src_node].kind == "parameter_declaration";
                if !is_param && graph.nodes[src_node].bytes.end > stmt_range.start {
                    return Err("The chosen vertex value is computed after this write.");
                }
            }
            let changes = link::StageChanges {
                declaration: format!("varying {ty} {varying}; (unchanged)"),
                assignment: format!("{varying} = {old_expr}; → {varying} = {from};"),
                before: format!("{} pixel read(s) unchanged", row.reads.len()),
                after: format!("{} pixel read(s) keep {varying}", row.reads.len()),
            };
            Ok((
                apply_edits(source, vec![(rhs_bytes, from.clone())])?,
                changes,
            ))
        }
        VaryingEdit::ReplaceRead {
            varying,
            read,
            text,
        } => {
            let (row, ty) = owned(source, graph, &rows, varying)?;
            let replacement = text.trim();
            if replacement.is_empty()
                || replacement.contains(';')
                || replacement.contains('\n')
                || replacement.contains('\r')
                || replacement.contains("//")
                || replacement.contains("/*")
            {
                return Err(EXPRESSION);
            }
            let &read_index = row
                .reads
                .iter()
                .find(|&&i| graph.nodes[i].id == *read)
                .ok_or("That pixel read no longer exists.")?;
            let use_site = graph.nodes[read_index].bytes.clone();
            // Type the replacement inside the real shader. Refuse anything that
            // changes the surrounding syntax or is not exactly the varying type.
            let mut probe = source.to_owned();
            probe.replace_range(use_site.clone(), replacement);
            let probe_graph = super::super::shader_graph(&probe, None)?;
            let replaced = use_site.start..use_site.start + replacement.len();
            let value = probe_graph
                .nodes
                .iter()
                .position(|n| n.bytes == replaced)
                .ok_or(EXPRESSION)?;
            if probe_graph.incomplete || parse(&probe)?.root_node().has_error() {
                return Err(EXPRESSION);
            }
            if simple_type(&probe, &probe_graph, value) != Some(ty) {
                return Err(EXACT);
            }
            let remaining = row.reads.len().saturating_sub(1);
            let note = if remaining == 0 {
                format!("{varying} (last read · write & declaration remain until removed)")
            } else {
                format!("{varying} ({remaining} other read(s) unchanged)")
            };
            let changes = link::StageChanges {
                declaration: format!("varying {ty} {varying}; (unchanged)"),
                assignment: format!("{} vertex write(s) unchanged", row.writes.len()),
                before: note,
                after: format!("{varying} → {replacement}"),
            };
            Ok((
                apply_edits(source, vec![(use_site, replacement.to_owned())])?,
                changes,
            ))
        }
        VaryingEdit::Reuse { varying, input } => {
            let (row, ty) = owned(source, graph, &rows, varying)?;
            if row.route.is_none() || row.writes.len() != 1 {
                return Err(UNCERTAIN);
            }
            let info = link::analyze(source, graph)?;
            let dest = info
                .inputs
                .iter()
                .find(|d| graph.nodes[d.node].id == *input && d.ty == ty)
                .ok_or(TYPE)?;
            if is_shadowed_at(source, graph, dest.node, varying) {
                return Err(SHADOWED);
            }
            let use_site = graph.nodes[dest.node].bytes.clone();
            let before = source[use_site.clone()].to_owned();
            if before == *varying {
                return Err("This pixel input already reads that varying.");
            }
            let changes = link::StageChanges {
                declaration: format!("varying {ty} {varying}; (reused)"),
                assignment: format!(
                    "{varying} = {}; (reused)",
                    row.expression.as_deref().unwrap_or("…")
                ),
                before,
                after: varying.clone(),
            };
            Ok((
                apply_edits(source, vec![(use_site, varying.clone())])?,
                changes,
            ))
        }
        VaryingEdit::Remove { varying } => {
            let (row, ty) = owned(source, graph, &rows, varying)?;
            if !row.reads.is_empty() {
                return Err(STILL_READ);
            }
            if row.writes.len() > 1 {
                return Err(UNCERTAIN);
            }
            let decl_range =
                standalone_declaration(source, graph, row.declarations[0]).ok_or(UNCERTAIN)?;
            let mut edits = vec![(removal_range(source, decl_range), String::new())];
            let assignment = if let Some(&write_id) = row.writes.first() {
                let (stmt_range, _, rhs) =
                    standalone_write(source, graph, write_id).ok_or(UNCERTAIN)?;
                if !pure_expression(source, graph, rhs) {
                    return Err("The vertex write may have side effects. Remove it in GLSL.");
                }
                let expr = source[graph.nodes[rhs].bytes.clone()].to_owned();
                edits.push((removal_range(source, stmt_range), String::new()));
                format!("Remove {varying} = {expr};")
            } else {
                "No vertex write to remove".to_owned()
            };
            let changes = link::StageChanges {
                declaration: format!("Remove varying {ty} {varying};"),
                assignment,
                before: "0 pixel reads (unused)".to_owned(),
                after: "Removed declaration and write".to_owned(),
            };
            Ok((apply_edits(source, edits)?, changes))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_graph::shader_graph;
    const SAMPLE: &str =
        include_str!("../../../../../examples/features/src/assets/stage-link.glsl");

    fn apply(src: &str, edit: VaryingEdit) -> Result<(String, link::StageChanges), &'static str> {
        let g = shader_graph(src, None)?;
        let (patch, changes) = manage_varying(src, &g, &edit)?;
        let mut out = src.to_owned();
        out.replace_range(patch.bytes, &patch.new_text);
        Ok((out, changes))
    }

    fn linked() -> String {
        let g = shader_graph(SAMPLE, None).unwrap();
        let info = link::analyze(SAMPLE, &g).unwrap();
        let dest = info
            .inputs
            .iter()
            .find(|i| i.local.as_deref() == Some("band"))
            .unwrap();
        let (patch, _) =
            link::pass_varying(SAMPLE, &g, "gradient", &g.nodes[dest.node].id, "meshUV").unwrap();
        let mut out = SAMPLE.to_owned();
        out.replace_range(patch.bytes, &patch.new_text);
        out
    }

    #[test]
    fn reuse_rename_replace_and_remove_preserve_other_reads_and_comments() {
        let with_comment = linked()
            .replace(
                "vec2 band = meshUV;",
                "vec2 band = meshUV; // first use\n    vec2 other = uv;",
            )
            .replace("return vec4(band,", "return vec4(band + other,");
        // Reuse meshUV for `other`.
        let g = shader_graph(&with_comment, None).unwrap();
        let info = link::analyze(&with_comment, &g).unwrap();
        let other_uv = info
            .inputs
            .iter()
            .find(|i| i.local.as_deref() == Some("other"))
            .unwrap();
        let (reused, _) = apply(
            &with_comment,
            VaryingEdit::Reuse {
                varying: "meshUV".into(),
                input: g.nodes[other_uv.node].id.clone(),
            },
        )
        .unwrap();
        assert!(reused.contains("vec2 other = meshUV;"));
        assert!(reused.contains("// first use"));

        // Rename updates declaration, write and both reads.
        let (renamed, _) = apply(
            &reused,
            VaryingEdit::Rename {
                varying: "meshUV".into(),
                name: "sharedUV".into(),
            },
        )
        .unwrap();
        assert!(renamed.contains("varying vec2 sharedUV;"));
        assert!(renamed.contains("sharedUV = gradient;"));
        assert!(renamed.contains("vec2 band = sharedUV; // first use"));
        assert!(renamed.contains("vec2 other = sharedUV;"));
        assert!(!renamed.contains("meshUV"));

        // Replace only one read; the other stays intact.
        let g2 = shader_graph(&renamed, None).unwrap();
        let row = varyings(&renamed, &g2)
            .into_iter()
            .find(|r| r.name == "sharedUV")
            .unwrap();
        assert_eq!(row.reads.len(), 2);
        let first_read = g2.nodes[row.reads[0]].id.clone();
        let (one_left, _) = apply(
            &renamed,
            VaryingEdit::ReplaceRead {
                varying: "sharedUV".into(),
                read: first_read,
                text: "uv".into(),
            },
        )
        .unwrap();
        assert!(one_left.contains("vec2 band = uv; // first use"));
        assert!(one_left.contains("vec2 other = sharedUV;"));

        // Removing while one read remains must fail closed.
        assert_eq!(
            apply(
                &one_left,
                VaryingEdit::Remove {
                    varying: "sharedUV".into()
                }
            )
            .err(),
            Some(STILL_READ)
        );

        // Replace the final read, then remove the unused write and declaration.
        let g3 = shader_graph(&one_left, None).unwrap();
        let row3 = varyings(&one_left, &g3)
            .into_iter()
            .find(|r| r.name == "sharedUV")
            .unwrap();
        let last_read = g3.nodes[row3.reads[0]].id.clone();
        let (unused, _) = apply(
            &one_left,
            VaryingEdit::ReplaceRead {
                varying: "sharedUV".into(),
                read: last_read,
                text: "vec2(0.0)".into(),
            },
        )
        .unwrap();
        let (removed, _) = apply(
            &unused,
            VaryingEdit::Remove {
                varying: "sharedUV".into(),
            },
        )
        .unwrap();
        assert!(!removed.contains("sharedUV"));
        assert!(removed.contains("// first use"));
        assert!(removed.contains("// Drag gradient"));
    }

    #[test]
    fn replace_read_requires_the_exact_varying_type() {
        let src = linked().replace(
            "float blue = 0.25;",
            "float blue = 0.25;\n    vec3 tint = vec3(0.5);\n    { vec4 uv = color; }",
        );
        let g = shader_graph(&src, None).unwrap();
        let row = varyings(&src, &g)
            .into_iter()
            .find(|r| r.name == "meshUV")
            .unwrap();
        let read = g.nodes[row.reads[0]].id.clone();
        let replace = |text: &str| {
            apply(
                &src,
                VaryingEdit::ReplaceRead {
                    varying: "meshUV".into(),
                    read: read.clone(),
                    text: text.into(),
                },
            )
        };
        for accepted in ["uv", "uv.yx", "screen", "vec2(0.5, 0.25)", "color.rg"] {
            let (out, _) = replace(accepted).unwrap_or_else(|e| panic!("{accepted}: {e}"));
            assert!(
                out.contains(&format!("vec2 band = {accepted};")),
                "{accepted}"
            );
        }
        // Implicit casts, later or nested names, invalid swizzles, ints and
        // compound expressions fail closed.
        for refused in [
            "0.5",
            "1",
            "color",
            "tint",
            "uv.xyz",
            "uv.z",
            "vec3(0.0)",
            "uv * 2.0",
            "blue",
            "tint.xy",
        ] {
            assert_eq!(replace(refused).err(), Some(EXACT), "{refused}");
        }
        assert_eq!(replace("uv;").err(), Some(EXPRESSION));
        assert_eq!(replace("uv // c").err(), Some(EXPRESSION));
        assert_eq!(replace("vec2(").err(), Some(EXPRESSION));
    }

    #[test]
    fn position_components_reopen_as_routes_and_can_be_managed() {
        let pixel_only = "#ifdef PIXEL\nvec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)\n{\n    vec2 band = uv;\n    vec2 other = uv;\n    return vec4(band + other, 0.25, 1.0) * color;\n}\n#endif\n";
        let g = shader_graph(pixel_only, None).unwrap();
        let (patch, _) = link::add_vertex_stage(pixel_only, &g).unwrap();
        let mut both = pixel_only.to_owned();
        both.replace_range(patch.bytes, &patch.new_text);
        let g = shader_graph(&both, None).unwrap();
        let info = link::analyze(&both, &g).unwrap();
        let band = info
            .inputs
            .iter()
            .find(|i| i.local.as_deref() == Some("band"))
            .unwrap();
        let (patch, _) =
            link::pass_varying(&both, &g, "pos.xy", &g.nodes[band.node].id, "meshUV").unwrap();
        let mut linked = both.clone();
        linked.replace_range(patch.bytes, &patch.new_text);
        let g = shader_graph(&linked, None).unwrap();
        let row = varyings(&linked, &g)
            .into_iter()
            .find(|r| r.name == "meshUV")
            .unwrap();
        let (producer, channel) = row.route.expect("position XY is a traceable route");
        assert_eq!(g.nodes[producer].kind, "parameter_declaration");
        assert_eq!(channel, "xy");
        assert_eq!(row.expression.as_deref(), Some("pos.xy"));
        let info = link::analyze(&linked, &g).unwrap();
        let other = info
            .inputs
            .iter()
            .find(|i| i.local.as_deref() == Some("other"))
            .unwrap();
        let (reused, _) = apply(
            &linked,
            VaryingEdit::Reuse {
                varying: "meshUV".into(),
                input: g.nodes[other.node].id.clone(),
            },
        )
        .unwrap();
        assert!(reused.contains("vec2 other = meshUV;"));
        // A swizzle the vertex stage does not offer is refused, not cast.
        assert_eq!(
            apply(
                &reused,
                VaryingEdit::ChangeProducer {
                    varying: "meshUV".into(),
                    from: "pos.yx".into(),
                },
            )
            .err(),
            Some(TYPE)
        );
    }

    #[test]
    fn reuse_refuses_shadowed_destination() {
        let shadowed = linked().replace(
            "return vec4(band,",
            "{ vec2 meshUV = uv; vec2 extra = uv; return vec4(extra, blue, 1.0); }\n    return vec4(band,",
        );
        let g = shader_graph(&shadowed, None).unwrap();
        let info = link::analyze(&shadowed, &g).unwrap();
        let extra = info
            .inputs
            .iter()
            .find(|i| i.local.as_deref() == Some("extra"))
            .unwrap();
        assert_eq!(
            apply(
                &shadowed,
                VaryingEdit::Reuse {
                    varying: "meshUV".into(),
                    input: g.nodes[extra.node].id.clone(),
                }
            )
            .err(),
            Some(SHADOWED)
        );
    }

    #[test]
    fn change_producer_and_refusals_for_hand_written_code() {
        let src = linked().replace(
            "float height = gradient.y;",
            "vec2 alt = VertexTexCoord.xy;\n    float height = gradient.y;",
        );
        let (changed, _) = apply(
            &src,
            VaryingEdit::ChangeProducer {
                varying: "meshUV".into(),
                from: "alt".into(),
            },
        )
        .unwrap();
        assert!(changed.contains("meshUV = alt;"));
        assert!(changed.contains("vec2 band = meshUV;"));

        // Conditional varying cannot be edited.
        let cond = linked().replace(
            "varying vec2 meshUV;",
            "#ifdef A\nvarying vec2 meshUV;\n#else\nvarying vec2 meshUV;\n#endif",
        );
        assert!(apply(
            &cond,
            VaryingEdit::Rename {
                varying: "meshUV".into(),
                name: "other".into()
            }
        )
        .is_err());

        // Engine varying cannot be renamed or removed.
        let eng = "vec4 effect(vec4 c, Image i, vec2 uv, vec2 s) { return VaryingColor; }";
        assert_eq!(
            apply(
                eng,
                VaryingEdit::Remove {
                    varying: "VaryingColor".into()
                }
            )
            .err(),
            Some(ENGINE)
        );
    }

    #[test]
    fn rename_preserves_shadowed_local_with_same_spelling() {
        let src = linked().replace(
            "return vec4(band,",
            "{ vec2 meshUV = vec2(0.0); band += meshUV; }\n    return vec4(band,",
        );
        let (renamed, _) = apply(
            &src,
            VaryingEdit::Rename {
                varying: "meshUV".into(),
                name: "gradUV".into(),
            },
        )
        .unwrap();
        assert!(renamed.contains("varying vec2 gradUV;"));
        assert!(renamed.contains("gradUV = gradient;"));
        assert!(renamed.contains("vec2 band = gradUV;"));
        assert!(renamed.contains("{ vec2 meshUV = vec2(0.0); band += meshUV; }"));
    }
}
