//! Typed views over authored tokens. Every proposal re-resolves the binding
//! against the current source, including reads outside the visible subgraph.
use super::{sockets, wires, ShaderGraph, ShaderPatch};
use serde::{Deserialize, Serialize};
use std::ops::Range;

#[derive(Serialize)]
pub struct Control {
    pub node: usize,
    pub ty: &'static str,
    /// The numbers behind each component. `vec3(1.0)` repeats its one number.
    /// `vec4(0.0, 0.0, 0.0, shade)` lists only the written color.
    pub parts: Vec<usize>,
    pub uses: Vec<usize>,
    pub exposable: bool,
    /// Offers a color for numbers that keep their own controls.
    pub color_only: bool,
}

impl Control {
    /// Whether one written number stands for every component.
    fn splat(&self) -> bool {
        matches!(self.parts.as_slice(), [a, b, ..] if a == b)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParameterEdit {
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub ty: String,
    #[serde(default)]
    pub values: Vec<Option<String>>,
}

fn width(ty: &str) -> Option<usize> {
    match ty {
        "float" | "bool" => Some(1),
        "vec2" => Some(2),
        "vec3" => Some(3),
        "vec4" => Some(4),
        "Image" => Some(0),
        _ => None,
    }
}

pub fn controls(source: &str, graph: &ShaderGraph) -> Vec<Control> {
    let nodes = &graph.nodes;
    let mut children = vec![vec![]; nodes.len()];
    let mut reads = vec![vec![]; nodes.len()];
    let mut grouped = vec![false; nodes.len()];
    let safe = !graph.incomplete && !graph.truncated && graph.lock.is_none();
    for (i, n) in nodes.iter().enumerate() {
        if let Some(p) = n.parent.filter(|_| n.kind != "comment") {
            children[p].push(i);
        }
        if let Some(binding) = n
            .uniform_source
            .or_else(|| n.wire.as_ref()?.binding)
            .or_else(|| n.socket?.binding)
            .or(n.constant)
        {
            reads[binding].push(i);
        }
    }
    let mut result = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        if grouped[i] {
            continue;
        }
        let mut color_only = false;
        let (ty, parts) = if let Some(u) = &n.uniform {
            let Some(t) = sockets::ty(&u.ty).filter(|t| width(t).is_some()) else {
                continue;
            };
            (t, vec![])
        } else if n.kind == "function_call" && n.builtin.is_some() {
            let [callee, list] = children[i].as_slice() else {
                continue;
            };
            let Some(t @ ("vec2" | "vec3" | "vec4")) =
                sockets::ty(&source[nodes[*callee].bytes.clone()])
            else {
                continue;
            };
            // A constructor converts whole numbers, so `vec3(1, 0, 0)` counts.
            let written = |a: usize| {
                let text = &source[nodes[a].bytes.clone()];
                nodes[a].numeric
                    && (wires::scalar(text) == Some("float")
                        || wires::scalar(text) == Some("int") && text.parse::<i32>().is_ok())
            };
            let args = &children[*list];
            match *args.as_slice() {
                _ if Some(args.len()) == width(t) && args.iter().all(|&a| written(a)) => {
                    for &a in args {
                        grouped[a] = true;
                    }
                    (t, args.clone())
                }
                [all] if t != "vec2" && written(all) => {
                    color_only = true;
                    (t, vec![all; width(t).unwrap_or(0)])
                }
                [r, g, b, _] if t == "vec4" && [r, g, b].into_iter().all(written) => {
                    color_only = true;
                    (t, vec![r, g, b])
                }
                _ => continue,
            }
        } else if n.numeric || n.kind == "bool_literal" {
            if n.parent.is_some_and(|p| nodes[p].numeric) {
                continue;
            }
            let t = wires::scalar(&source[n.bytes.clone()]);
            let Some(t) = t.filter(|t| {
                matches!(*t, "float" | "bool") || *t == "int" && n.kind == "preproc_arg"
            }) else {
                continue;
            };
            (t, vec![i])
        } else {
            continue;
        };
        // Plain helper parameters are input-only. Qualifiers and overloads
        // have no resolved signature and remain editable through source.
        let helper_input = n.parent.is_some_and(|p| {
            if nodes[p].kind != "argument_list" {
                return false;
            }
            let Some(function) = nodes[p]
                .parent
                .and_then(|call| nodes[call].callee)
                .and_then(|idx| nodes[idx].function.as_ref())
            else {
                return false;
            };
            children[p]
                .iter()
                .position(|arg| *arg == i)
                .and_then(|j| function.input_types.get(j))
                .is_some_and(|t| t == ty)
                && n.socket
                    .is_some_and(|s| !source[s.statement..].starts_with("const "))
        });
        let exposable = safe
            && (!parts.is_empty() && (parts.len() == 1 || Some(parts.len()) == width(ty)))
            && !source[n.bytes.clone()].contains("/*")
            && !source[n.bytes.clone()].contains("//")
            && (helper_input
                || n.socket.is_some_and(|s| s.input)
                || n.wire.as_ref().is_some_and(|w| w.name.is_some()) && !reads[i].is_empty());
        result.push(Control {
            node: i,
            ty,
            parts,
            uses: std::mem::take(match n.parent {
                Some(define) if n.kind == "preproc_arg" => &mut reads[define],
                _ => &mut reads[i],
            }),
            exposable,
            color_only,
        });
    }
    result
}

const UNSAFE: &str = "Ambiguous, shadowed or unsupported references. Edit this binding in GLSL.";
const INVALID: &str = "Provide a complete value of the declared type using finite GLSL literals.";

fn literal(ty: &str, value: &str) -> bool {
    if ty == "bool" {
        return matches!(value, "true" | "false");
    }
    if ty == "int" {
        return wires::scalar(value) == Some("int") && value.parse::<i32>().is_ok();
    }
    value.len() <= 64
        && !value.starts_with('+')
        && wires::scalar(value) == Some("float")
        && value
            .strip_suffix(['f', 'F'])
            .unwrap_or(value)
            .parse::<f32>()
            .is_ok_and(f32::is_finite)
}

pub(super) fn check_name(
    source: &str,
    graph: &ShaderGraph,
    name: &str,
) -> Result<(), &'static str> {
    check_identifier(graph, name)?;
    if graph.nodes.iter().any(|n| &source[n.bytes.clone()] == name) {
        return Err("Choose an unused, non-reserved GLSL identifier without shadowing.");
    }
    Ok(())
}

// The wrapper declares uniforms, attributes and varyings before user code.
// A custom void effect supplies its own main texture.
fn supplied_name(graph: &ShaderGraph, name: &str) -> bool {
    if super::catalog::supplied(name, "any").is_some() {
        return true;
    }
    graph
        .nodes
        .iter()
        .filter_map(|n| n.function.as_ref())
        .any(|f| {
            let vertex = f.name == "position";
            let pixel = f.name == "effect";
            (vertex || pixel) && matches!(name, "VaryingTexCoord" | "VaryingColor")
                || vertex
                    && (name == "VertexPosition"
                        || super::catalog::supplied(name, "vertex").is_some())
                || pixel && name == "MainTex" && f.output.as_deref() == Some("vec4")
        })
}

pub(super) fn check_identifier(graph: &ShaderGraph, name: &str) -> Result<(), &'static str> {
    const RESERVED:&str="attribute const uniform varying buffer shared coherent volatile restrict readonly writeonly atomic_uint layout centroid flat smooth noperspective patch sample invariant precise break continue do for while switch case default if else subroutine in out inout float double int void bool true false uint lowp mediump highp precision discard return struct extern number Image CubeImage ArrayImage VolumeImage Texel effect position main texture sampler filter sizeof cast namespace using class union enum typedef template this resource goto inline noinline public static input output interface long short half fixed unsigned superp asm common partition active packed row_major then";
    if name.is_empty()
        || name.len() > 96
        || name.as_bytes()[0].is_ascii_digit()
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        || name.contains("__")
        || name.starts_with("gl_")
        || name.starts_with("love_")
        || RESERVED.split_whitespace().any(|w| w == name)
        || [
            "vec", "ivec", "uvec", "bvec", "dvec", "mat", "dmat", "sampler", "isampler",
            "usampler", "image", "iimage", "uimage",
        ]
        .iter()
        .any(|p| {
            name.strip_prefix(p).is_some_and(|s| {
                s.starts_with(|c: char| c.is_ascii_digit()) || s.starts_with("Cube")
            })
        })
        || supplied_name(graph, name)
        || matches!(
            name,
            "PIXEL" | "VERTEX" | "texture2D" | "textureCube" | "texture3D" | "texture2DArray"
        )
    {
        return Err("Choose a name that GLSL and LÖVE do not reserve or supply.");
    }
    Ok(())
}

pub(super) fn check_result_name(graph: &ShaderGraph, name: &str) -> Result<(), &'static str> {
    check_identifier(graph, name)?;
    if name.starts_with("tua")
        || matches!(
            name,
            "time"
                | "passDirection"
                | "noiseTexture"
                | "normalTexture"
                | "distortTexture"
                | "paletteTexture"
        )
        || (1..=4).any(|arity| super::ports::signature(name, arity).is_some())
    {
        return Err("Choose a result name distinct from shader inputs and functions.");
    }
    Ok(())
}

// Rename only tokens resolved to this exact declaration. Refuse a partial
// rename when a shadow, macro, write or unsupported scope obscures a use.
pub(super) fn rename_result(
    source: &str,
    graph: &ShaderGraph,
    node: &super::GraphNode,
    name: &str,
) -> Result<ShaderPatch, &'static str> {
    if graph.incomplete || graph.truncated || graph.lock.is_some() {
        return Err(UNSAFE);
    }
    check_result_name(graph, name)?;
    check_name(source, graph, name)?;
    let nodes = &graph.nodes;
    let socket = node.socket.ok_or(UNSAFE)?;
    let decl = socket.local.ok_or(UNSAFE)?;
    let old = &source[nodes[decl].bytes.clone()];
    let owner = &nodes[socket.owner];
    let mut edits = vec![(nodes[decl].bytes.clone(), name.to_owned())];
    for (i, read) in nodes.iter().enumerate() {
        if read.kind != "identifier" || i == decl {
            continue;
        }
        let word = &source[read.bytes.clone()];
        let inside = owner.bytes.contains(&read.bytes.start);
        if !inside || word != old {
            continue;
        }
        if read
            .socket
            .and_then(|s| s.binding)
            .is_none_or(|b| nodes[b].id != node.id)
            || !sockets::proven_read(nodes, read)
        {
            return Err(UNSAFE);
        }
        edits.push((read.bytes.clone(), name.to_owned()));
    }
    apply(source, edits)
}

pub(super) fn apply(
    source: &str,
    mut edits: Vec<(Range<usize>, String)>,
) -> Result<ShaderPatch, &'static str> {
    edits.sort_by_key(|(r, _)| (r.start, r.end));
    let start = edits.first().ok_or(INVALID)?.0.start;
    let mut end = start;
    let mut text = String::new();
    for (r, value) in edits {
        text.push_str(source.get(end..r.start).ok_or(UNSAFE)?);
        text.push_str(&value);
        end = r.end;
    }
    wires::checked_patch(source, start..end, text)
}

pub(super) fn edit(
    source: &str,
    graph: &ShaderGraph,
    id: &str,
    edit: &ParameterEdit,
) -> Result<ShaderPatch, &'static str> {
    let nodes = &graph.nodes;
    if graph.incomplete || graph.truncated {
        return Err(UNSAFE);
    }
    let name = &edit.name;
    let mut edits = vec![];
    let declare = |ty: &str| {
        let start = nodes
            .iter()
            .find(|n| {
                n.parent.is_none()
                    && n.kind != "comment"
                    && !source[n.bytes.clone()].starts_with("#pragma")
            })
            .map_or(source.len(), |n| n.bytes.start);
        let newline = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let prefix = if start > 0 && !source[..start].ends_with(['\n', '\r']) {
            newline
        } else {
            ""
        };
        let ty = if ty == "float" { "number" } else { ty };
        (
            start..start,
            format!("{prefix}extern {ty} {name};{newline}"),
        )
    };
    if edit.kind != "set" && graph.lock.is_some() {
        return Err(UNSAFE);
    }
    if edit.kind == "declare" {
        check_name(source, graph, name)?;
        width(&edit.ty).ok_or(INVALID)?;
        return apply(source, vec![declare(&edit.ty)]);
    }
    let c = controls(source, graph)
        .into_iter()
        .find(|c| nodes[c.node].id == id)
        .ok_or(UNSAFE)?;
    let node = &nodes[c.node];
    if edit.kind == "set" && c.splat() && edit.values.len() == c.parts.len() {
        // `vec3(1.0)` becomes `vec3(1.0, 0.5, 0.2)` once its channels differ.
        let bytes = nodes[c.parts[0]].bytes.clone();
        let values: Vec<_> = edit
            .values
            .iter()
            .map(|v| v.as_deref().unwrap_or(&source[bytes.clone()]))
            .collect();
        if edit.values.iter().flatten().any(|v| !literal(c.ty, v)) {
            return Err(INVALID);
        }
        let text = if values.iter().all(|v| *v == values[0]) {
            values[0].to_owned()
        } else {
            values.join(", ")
        };
        edits.push((bytes, text));
        return apply(source, edits);
    }
    if edit.kind == "set" && !c.parts.is_empty() && edit.values.len() == c.parts.len() {
        for (&part, value) in c.parts.iter().zip(&edit.values) {
            if let Some(value) = value {
                if !literal(c.ty, value) {
                    return Err(INVALID);
                }
                let bytes = nodes[part].bytes.clone();
                let replacement = super::literal_text(source, bytes.start, value);
                edits.push((bytes, replacement));
            }
        }
        return apply(source, edits);
    }
    let mut declaration = node.bytes.clone();
    let (old, replacement) = match edit.kind.as_str() {
        "expose" if c.exposable => {
            check_name(source, graph, name)?;
            edits.push(declare(c.ty));
            if let Some(local) = node.wire.as_ref().and_then(|w| w.name.as_deref()) {
                let mut n = node;
                while n.kind != "local_declaration" {
                    n = &nodes[n.parent.ok_or(UNSAFE)?];
                }
                declaration = n.bytes.clone();
                if !source[declaration.clone()].ends_with(';')
                    || source[declaration.clone()].contains(',')
                {
                    return Err(UNSAFE);
                }
                edits.push((declaration.clone(), String::new()));
                (local, name.clone())
            } else {
                edits.push((declaration, name.clone()));
                return apply(source, edits);
            }
        }
        "rename" | "demote" => {
            let u = node.uniform.as_ref().ok_or(UNSAFE)?;
            if u.shadowed != u.outside {
                return Err(UNSAFE);
            }
            if edit.kind == "rename" {
                check_name(source, graph, name)?;
                let offset =
                    source[declaration.clone()].rfind(&u.name).ok_or(UNSAFE)? + declaration.start;
                edits.push((offset..offset + u.name.len(), name.clone()));
                (u.name.as_str(), name.clone())
            } else {
                if edit.values.len() != width(c.ty).ok_or(INVALID)? || edit.values.is_empty() {
                    return Err(INVALID);
                }
                let values = edit
                    .values
                    .iter()
                    .map(|v| v.as_deref().filter(|s| literal(c.ty, s)).ok_or(INVALID))
                    .collect::<Result<Vec<_>, _>>()?;
                let value = match values.as_slice() {
                    [v] if v.starts_with('-') => format!("({v})"),
                    [v] => v.to_string(),
                    _ => format!("{}({})", c.ty, values.join(", ")),
                };
                edits.push((declaration.clone(), String::new()));
                (u.name.as_str(), value)
            }
        }
        _ => return Err(UNSAFE),
    };
    let decl = &source[declaration.clone()];
    if decl.contains("/*") || decl.contains("//") {
        return Err(UNSAFE);
    }
    for (i, n) in nodes.iter().enumerate() {
        if declaration.contains(&n.bytes.start) || &source[n.bytes.clone()] != old {
            continue;
        }
        // A single argument can have the exact range of its argument list.
        // Check the leaf once and still reject unresolved or shadowed names.
        if nodes
            .get(i + 1)
            .is_some_and(|child| child.parent == Some(i) && child.bytes == n.bytes)
        {
            continue;
        }
        if n.kind != "identifier" || c.uses.binary_search(&i).is_err() {
            return Err(UNSAFE);
        }
        if edit.kind == "expose"
            && !n
                .socket
                .is_some_and(|socket| socket.input && socket.binding == Some(c.node))
        {
            return Err(UNSAFE);
        }
        edits.push((n.bytes.clone(), replacement.clone()));
    }
    apply(source, edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn change(
        source: &str,
        token: &str,
        kind: &str,
        name: &str,
        values: &[&str],
    ) -> Result<String, &'static str> {
        let g = super::super::shader_graph(source, None)?;
        let id = controls(source, &g)
            .iter()
            .find(|c| &source[g.nodes[c.node].bytes.clone()] == token)
            .map_or("", |c| g.nodes[c.node].id.as_str());
        let p = edit(
            source,
            &g,
            id,
            &ParameterEdit {
                kind: kind.into(),
                name: name.into(),
                ty: "Image".into(),
                values: values
                    .iter()
                    .map(|s| (!s.is_empty()).then(|| s.to_string()))
                    .collect(),
            },
        )?;
        let mut result = source.to_owned();
        result.replace_range(p.bytes, &p.new_text);
        Ok(result)
    }

    #[test]
    fn single_argument_expose_rename_demote_round_trip() {
        for expr in ["sin(0.5)", "cos( 0.5 )", "vec4(0.5)"] {
            let src = format!("vec4 f(){{return vec4({expr});}}");
            let exposed = change(&src, "0.5", "expose", "level", &[]).unwrap();
            let renamed = change(&exposed, "extern number level;", "rename", "gain", &[]).unwrap();
            assert_eq!(renamed, exposed.replace("level", "gain"));
            let local = change(&renamed, "extern number gain;", "demote", "", &["0.75"]).unwrap();
            assert_eq!(local.trim(), src.replace("0.5", "0.75"));
        }
        let shadow = "extern number level; float f(float level){return sin(level);}";
        assert!(change(shadow, "extern number level;", "rename", "gain", &[]).is_err());
    }

    #[test]
    fn shared_constant_round_trip() {
        let src = "// head\r\nfloat f(){const float k = 0.125; return k + k; /* k */}\r\n";
        let exposed = change(src, "0.125", "expose", "gain", &[]).unwrap();
        assert_eq!(
            exposed,
            "// head\r\nextern number gain;\r\nfloat f(){ return gain + gain; /* k */}\r\n"
        );
        let renamed = change(&exposed, "extern number gain;", "rename", "scale", &[]).unwrap();
        assert!(renamed.contains("return scale + scale;"));
        let local = change(&renamed, "extern number scale;", "demote", "", &["-0.75"]).unwrap();
        assert!(local.contains("return (-0.75) + (-0.75); /* k */"));
    }

    #[test]
    fn condition_uses_point_at_the_boolean_identifier() {
        let decl = "extern bool enabled;";
        for condition in ["enabled", "!enabled", "(enabled)"] {
            let src = format!("{decl} bool f(){{if ({condition}) {{return true;}} return false;}}");
            let graph = super::super::shader_graph(&src, None).unwrap();
            let control = controls(&src, &graph)
                .into_iter()
                .find(|c| graph.nodes[c.node].uniform.is_some())
                .unwrap();
            assert_eq!(control.uses.len(), 1);
            let start = src.rfind("enabled").unwrap();
            assert_eq!(
                graph.nodes[control.uses[0]].bytes,
                start..start + "enabled".len()
            );
            assert_eq!(
                change(&src, decl, "rename", "activeFlag", &[]).unwrap(),
                src.replace("enabled", "activeFlag")
            );
            assert!(change(&src, decl, "demote", "", &["true"])
                .unwrap()
                .contains(&format!("if ({})", condition.replace("enabled", "true"))));
        }
        let shadow =
            format!("{decl} bool f(bool enabled){{if (enabled) return false; return true;}}");
        assert!(change(&shadow, decl, "rename", "activeFlag", &[]).is_err());
    }

    #[test]
    fn negative_controls_preserve_spacing_and_comments() {
        for (before, after) in [
            ("uv.x-0.5", "uv.x- -0.7"),
            ("uv.x - 0.5", "uv.x - -0.7"),
            ("uv.x-/*keep*/0.5", "uv.x-/*keep*/-0.7"),
        ] {
            let src = format!("float f(vec2 uv){{return {before};}}");
            assert_eq!(
                change(&src, "0.5", "set", "", &["-0.7"]).unwrap(),
                src.replace(before, after)
            );
        }
    }

    #[test]
    fn typed_values_keep_authored_tokens() {
        let token = "vec4(2.000, 0.20, 3e-1, 0.7500)";
        let src = format!("vec4 f(){{bool flag=true; return {token};}}");
        let changed = change(&src, token, "set", "", &["", "0.7", "", ""]).unwrap();
        assert_eq!(changed, src.replace("0.20", "0.7"));
        assert!(change(&src, "true", "set", "", &["false"])
            .unwrap()
            .contains("flag=false"));
        assert!(change(&src, token, "expose", "tint", &[])
            .unwrap()
            .contains("extern vec4 tint;"));
        assert!(change(&src, "", "declare", "noiseMap", &[])
            .unwrap()
            .starts_with("extern Image noiseMap;"));
        for value in ["1", "NaN", "2.0;", "true", "1e1000"] {
            assert!(change(&src, token, "set", "", &[value, "", "", ""]).is_err());
        }
    }
    #[test]
    fn written_colors_offer_rgb_and_keep_the_rest() {
        let body = |token: &str| {
            format!("vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){{float shade = uv.x; return vec4({token});}}")
        };
        for (token, values, after) in [
            // Whole numbers become floats only where the color changes.
            (
                "vec3(1, 0, 0), 1.0",
                &["", "0.5", ""][..],
                "vec3(1, 0.5, 0), 1.0",
            ),
            // One number splits into channels, and stays one while they agree.
            (
                "vec3(1.0), 1.0",
                &["", "0.5", "0.2"],
                "vec3(1.0, 0.5, 0.2), 1.0",
            ),
            (
                "vec3( /*k*/ 1.0 ), 1.0",
                &["0.5", "0.5", "0.5"],
                "vec3( /*k*/ 0.5 ), 1.0",
            ),
            ("vec3(1), 1.0", &["", "", "0.0"], "vec3(1, 1, 0.0), 1.0"),
            // A calculated alpha stays as written.
            (
                "vec4(0.0, 0.0, 0.0, shade * 0.5)",
                &["1.0", "", "0.2"],
                "vec4(1.0, 0.0, 0.2, shade * 0.5)",
            ),
        ] {
            let call = if token.starts_with("vec4") {
                token
            } else {
                token.rsplit_once(", ").unwrap().0
            };
            let src = body(token);
            assert_eq!(
                change(&src, call, "set", "", values).unwrap(),
                body(after),
                "{token}"
            );
        }
        let src = body("vec4(0.0, 0.0, 0.0, shade)");
        let call = "vec4(0.0, 0.0, 0.0, shade)";
        assert!(change(&src, call, "expose", "ink", &[]).is_err());
        for (token, count) in [
            ("vec4(0.0, 0.0, 0.0, shade)", 1),
            ("vec3(shade, 0.0, 0.0), 1.0", 0),
            ("vec2(1.0), 0.0, 1.0", 0),
            ("vec3(1u, 0, 0), 1.0", 0),
        ] {
            let src = body(token);
            let graph = super::super::shader_graph(&src, None).unwrap();
            let found = controls(&src, &graph);
            assert_eq!(
                found.iter().filter(|c| c.color_only).count(),
                count,
                "{token}"
            );
        }
        // The single number keeps its own control.
        let src = body("vec3(0.5), 1.0");
        let exposed = change(&src, "0.5", "expose", "level", &[]).unwrap();
        assert!(exposed.contains("vec3(level)"));
    }

    #[test]
    fn graph_names_respect_the_active_love_stage() {
        let pixel = "vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){return vec4(0.5);}";
        for name in [
            "MainTex",
            "VaryingTexCoord",
            "VaryingColor",
            "TransformMatrix",
            "ClipSpaceFromView",
        ] {
            assert!(change(pixel, "0.5", "expose", name, &[]).is_err(), "{name}");
            assert!(change(pixel, "", "declare", name, &[]).is_err(), "{name}");
        }
        assert!(change(pixel, "0.5", "expose", "amp", &[]).is_ok());
        let vertex = "vec4 position(mat4 m, vec4 v){return m*v;}";
        assert!(change(vertex, "", "declare", "VertexPosition", &[]).is_err());
        assert!(change(vertex, "", "declare", "MainTex", &[]).is_ok());
        assert!(change(pixel, "", "declare", "VertexPosition", &[]).is_ok());
    }

    #[test]
    fn parameter_edits_fail_closed() {
        let decl = "extern number gain;";
        for tail in [
            "float f(float gain){return gain;}",
            "float f(){float gain=2.0;return gain;}",
            "#ifdef A\nfloat f(){return gain;}\n#endif",
            "extern number gain;",
            "float f(){return gain + ;}",
        ] {
            assert!(
                change(&format!("{decl}\n{tail}"), decl, "demote", "", &["0.5"]).is_err(),
                "{tail}"
            );
        }
        let other_const = "float f(){const float x=1.0; const float y=x+0.5;return y;}";
        assert!(change(other_const, "1.0", "expose", "gain", &[]).is_err());
        let src = "extern number gain; float f(float x){return x * gain;}";
        for name in [
            "gl_gain", "gain", "x", "f", "bad name", "vec3", "float", "1v",
        ] {
            assert!(change(src, decl, "rename", name, &[]).is_err());
        }
        assert!(change(src, decl, "demote", "", &[]).is_err());
    }
}
