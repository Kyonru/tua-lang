//! Preview probes: one instrumented copy of the pixel stage that can paint any
//! previewable value, selected at draw time by the `tuaProbe` uniform.
//!
//! Instrumentation only inserts text on existing lines, so the user's line
//! numbers survive LÖVE's `#line 1 1` marker. Every inserted value is copied
//! from an exact byte range and evaluated where its statement would run.
use super::{sockets, ShaderGraph};
use crate::shader_validation::{shader_compile_units, ShaderStage, ShaderTarget};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Upper bound on instrumented values in one program. Larger requests must
/// name the nodes they show.
const MAX_SELECTORS: usize = 256;
/// LÖVE draws a pixel-only shader with this vertex stage.
const DEFAULT_VERTEX: &str =
    "vec4 position(mat4 clipSpaceFromLocal, vec4 localPosition) { return clipSpaceFromLocal * localPosition; }\n";
/// Uniforms and painters shared by every probe. One line, so lines stay put.
/// Explicit `mediump` keeps uniform precision equal across GLES stages.
const PRELUDE: &str = "uniform mediump int tuaProbe; uniform mediump int tuaProbeChannel; uniform mediump float tuaProbeSigned; uniform mediump float tuaProbeRange; \
vec4 tuaProbe_paint(vec4 c) { if (any(notEqual(c, c)) || any(greaterThan(abs(c), vec4(65000.0)))) return vec4(1.0, 0.0, 1.0, 1.0); \
if (tuaProbeRange > 0.5) { if (any(greaterThan(c, vec4(1.0)))) return vec4(1.0, 0.45, 0.0, 1.0); if (any(lessThan(c, vec4(0.0)))) return vec4(0.0, 0.55, 1.0, 1.0); } \
if (tuaProbeChannel > 0) { float v = tuaProbeChannel == 1 ? c.r : tuaProbeChannel == 2 ? c.g : tuaProbeChannel == 3 ? c.b : c.a; c = vec4(vec3(v), 1.0); } \
if (tuaProbeSigned > 0.5) c.rgb = c.rgb * 0.5 + 0.5; return c; } \
vec4 tuaProbe_show(float v) { return tuaProbe_paint(vec4(vec3(v), 1.0)); } \
vec4 tuaProbe_show(vec2 v) { return tuaProbe_paint(vec4(v, 0.0, 1.0)); } \
vec4 tuaProbe_show(vec3 v) { return tuaProbe_paint(vec4(v, 1.0)); } \
vec4 tuaProbe_show(vec4 v) { return tuaProbe_paint(v); } \
vec4 tuaProbe_show(bool v) { return tuaProbe_show(v ? 1.0 : 0.0); } \
vec4 tuaProbe_show(int v) { return tuaProbe_show(float(v)); } \
vec4 tuaProbe_final(vec4 c) { return (tuaProbeChannel > 0 || tuaProbeSigned > 0.5 || tuaProbeRange > 0.5) ? tuaProbe_paint(c) : c; } \
vec4 tuaProbe_none() { float s = mod(floor((VaryingTexCoord.x + VaryingTexCoord.y) * 12.0), 2.0); return vec4(vec3(0.22 + 0.12 * s), 1.0); } ";

pub const NO_PIXEL: &str = "Add a vec4 effect() function to preview this shader.";
pub const CUSTOM_EFFECT: &str =
    "Previews of void effect() and multiple canvases are not supported yet.";
pub const AMBIGUOUS: &str =
    "This shader defines effect() more than once. Choose one configuration in GLSL.";
pub const INCOMPLETE: &str = "Finish the GLSL to preview it.";
pub const RESERVED: &str = "Names starting with tuaProbe are reserved for previews.";
pub const SIDE_EFFECTS: &str =
    "This value changes state when evaluated. Preview a value without assignments.";
pub const SHARED_DECLARATION: &str =
    "Values in a declaration with several names cannot be previewed yet.";
pub const COMMENT: &str = "Remove the line comment inside this value to preview it.";
pub const OUTSIDE: &str = "Only values in the pixel effect() are previewed so far.";
pub const NOT_PREVIEWABLE: &str = "This value is not inside a previewable statement.";
pub const INCLUDES: &str = "Previews of shaders with #include are not supported yet.";
pub const TOO_MANY: &str = "Too many previews in one request. Show fewer at once.";

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProbeOptions {
    /// Graph node ids to instrument. All previewable values when absent.
    #[serde(default)]
    pub nodes: Option<Vec<String>>,
}

#[derive(Serialize)]
pub struct Probe {
    pub language: &'static str,
    /// The instrumented user source, line for line with the original.
    pub source: String,
    /// LÖVE 11.5 GLES units, exactly as LÖVE wraps them on mobile and web.
    pub pixel: String,
    pub vertex: String,
    pub selectors: Vec<Selector>,
    pub refusals: Vec<Refusal>,
    pub inputs: Vec<RuntimeInput>,
}

#[derive(Serialize)]
pub struct Selector {
    pub node: usize,
    pub index: usize,
    #[serde(rename = "type")]
    pub ty: &'static str,
    /// Inside a conditional block: other pixels show the no-value pattern.
    pub branch: bool,
    /// Inside a loop: the preview shows the first iteration.
    #[serde(rename = "loop")]
    pub in_loop: bool,
}

#[derive(Serialize)]
pub struct Refusal {
    pub node: usize,
    pub reason: &'static str,
}

/// A value the game supplies with `shader:send`.
#[derive(Serialize)]
pub struct RuntimeInput {
    pub node: usize,
    pub name: String,
    #[serde(rename = "type")]
    pub ty: &'static str,
    pub external: bool,
}

fn previewable(ty: &str) -> bool {
    matches!(
        ty,
        "float" | "vec2" | "vec3" | "vec4" | "bool" | "int" | "Image"
    )
}

fn show(ty: &str, value: &str) -> String {
    if ty == "Image" {
        format!("tuaProbe_show(Texel({value}, VaryingTexCoord.st))")
    } else {
        format!("tuaProbe_show({value})")
    }
}

pub fn probe(
    source: &str,
    graph: &ShaderGraph,
    options: &ProbeOptions,
) -> Result<Probe, &'static str> {
    if graph.incomplete || graph.truncated {
        return Err(INCOMPLETE);
    }
    if source.contains("tuaProbe") {
        return Err(RESERVED);
    }
    if super::macros::has_includes(source) {
        return Err(INCLUDES);
    }
    let nodes = &graph.nodes;
    let text = |i: usize| &source[nodes[i].bytes.clone()];
    let mut children = vec![Vec::new(); nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        if let Some(p) = n.parent.filter(|_| n.kind != "comment") {
            children[p].push(i);
        }
    }
    let effects: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.function.as_ref().is_some_and(|f| f.name == "effect"))
        .map(|(i, _)| i)
        .collect();
    let [effect] = effects.as_slice() else {
        return Err(if effects.is_empty() {
            NO_PIXEL
        } else {
            AMBIGUOUS
        });
    };
    let effect = *effect;
    let function = nodes[effect].function.as_ref().unwrap();
    if sockets::stage(function) != "pixel" {
        return Err(if function.output.as_deref() == Some("void") {
            CUSTOM_EFFECT
        } else {
            NO_PIXEL
        });
    }
    let body = *children[effect]
        .last()
        .filter(|&&b| nodes[b].kind == "compound_statement")
        .ok_or(NO_PIXEL)?;
    let inside = |i: usize| {
        let mut current = Some(i);
        while let Some(c) = current {
            if c == effect {
                return true;
            }
            current = nodes[c].parent;
        }
        false
    };
    let wanted: Option<BTreeSet<&str>> = options
        .nodes
        .as_ref()
        .map(|ids| ids.iter().map(String::as_str).collect());
    let requested = |i: usize| {
        wanted
            .as_ref()
            .is_none_or(|w| w.contains(nodes[i].id.as_str()))
    };

    let mut selectors = Vec::new();
    let mut refusals = Vec::new();
    let mut inserts: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut seen: BTreeMap<(usize, String), usize> = BTreeMap::new();
    let body_start = nodes[body].bytes.start + 1;
    let mut add = |node: usize,
                   at: usize,
                   ty: &'static str,
                   value: String,
                   branch: bool,
                   in_loop: bool,
                   selectors: &mut Vec<Selector>|
     -> Result<(), &'static str> {
        let key = (at, format!("{ty}:{value}"));
        let index = match seen.get(&key) {
            Some(&index) => index,
            None => {
                let index = seen.len();
                if index >= MAX_SELECTORS {
                    return Err(TOO_MANY);
                }
                seen.insert(key, index);
                inserts.entry(at).or_default().push(format!(
                    "if (tuaProbe == {index}) return {}; ",
                    show(ty, &value)
                ));
                index
            }
        };
        selectors.push(Selector {
            node,
            index,
            ty,
            branch,
            in_loop,
        });
        Ok(())
    };

    // Parameters and runtime inputs show their value on entry.
    let parameters: BTreeSet<&str> = function.inputs.iter().map(String::as_str).collect();
    let mut inputs = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        if let Some(u) = &n.uniform {
            let Some(ty) = sockets::ty(&u.ty).filter(|t| previewable(t)) else {
                continue;
            };
            inputs.push(RuntimeInput {
                node: i,
                name: u.name.clone(),
                ty,
                external: u.external,
            });
            if requested(i) && !parameters.contains(u.name.as_str()) {
                add(
                    i,
                    body_start,
                    ty,
                    u.name.clone(),
                    false,
                    false,
                    &mut selectors,
                )?;
            }
        } else if n.kind == "parameter_declaration" && requested(i) {
            let Some(socket) = n.socket.filter(|s| s.owner == effect && previewable(s.ty)) else {
                continue;
            };
            if let Some(&name) = children[i].last() {
                add(
                    i,
                    body_start,
                    socket.ty,
                    text(name).to_owned(),
                    false,
                    false,
                    &mut selectors,
                )?;
            }
        }
    }

    let in_loop = |mut i: usize| {
        while let Some(p) = nodes[i].parent {
            if p == effect {
                return false;
            }
            if matches!(
                nodes[p].kind,
                "for_statement" | "while_statement" | "do_statement"
            ) {
                return true;
            }
            i = p;
        }
        false
    };
    let statement_of = |block: usize, start: usize| {
        children[block]
            .iter()
            .flat_map(|&list| children[list].iter().copied())
            .find(|&s| nodes[s].bytes.start == start)
    };
    let has_side_effects = |root: usize| {
        let range = nodes[root].bytes.clone();
        nodes.iter().any(|n| {
            matches!(n.kind, "assignment_expression" | "update_expression")
                && range.start <= n.bytes.start
                && n.bytes.end <= range.end
        })
    };
    let assigned = |i: usize| {
        let mut current = i;
        while let Some(p) = nodes[current].parent {
            if matches!(nodes[p].kind, "assignment_expression" | "update_expression")
                && children[p].first() == Some(&current)
            {
                return true;
            }
            if nodes[p].kind.ends_with("statement") || nodes[p].kind == "local_declaration" {
                return false;
            }
            current = p;
        }
        false
    };

    for (i, n) in nodes.iter().enumerate() {
        if !requested(i) {
            continue;
        }
        if !inside(i) {
            // Requested values elsewhere explain why they have no preview.
            if wanted.is_some() && n.socket.is_some_and(|s| previewable(s.ty)) {
                refusals.push(Refusal {
                    node: i,
                    reason: OUTSIDE,
                });
            }
            continue;
        }
        // A local declaration shows its name's value after the statement.
        if n.kind == "local_declaration" {
            let Some(&list) = children[i].first() else {
                continue;
            };
            let declarators = &children[list];
            let [declarator] = declarators.as_slice() else {
                refusals.push(Refusal {
                    node: i,
                    reason: SHARED_DECLARATION,
                });
                continue;
            };
            let parts = &children[*declarator];
            let Some(&ty_node) = parts.first().filter(|&&t| nodes[t].kind == "type") else {
                continue;
            };
            let Some(ty) = text(ty_node)
                .split_whitespace()
                .last()
                .and_then(sockets::ty)
            else {
                continue;
            };
            let Some(&name) = parts.get(1).filter(|&&p| nodes[p].kind == "identifier") else {
                continue;
            };
            if !previewable(ty) {
                continue;
            }
            let Some((block, _)) = super::wires::context(nodes, i) else {
                refusals.push(Refusal {
                    node: i,
                    reason: NOT_PREVIEWABLE,
                });
                continue;
            };
            add(
                i,
                n.bytes.end,
                ty,
                text(name).to_owned(),
                block != body,
                in_loop(i),
                &mut selectors,
            )?;
            continue;
        }
        let Some(socket) = n.socket.filter(|s| previewable(s.ty)) else {
            continue;
        };
        if n.kind == "parameter_declaration" || assigned(i) {
            continue;
        }
        if socket.owner != effect || socket.stage != "pixel" {
            if wanted.is_some() {
                refusals.push(Refusal {
                    node: i,
                    reason: OUTSIDE,
                });
            }
            continue;
        }
        let Some((block, start)) = super::wires::context(nodes, i) else {
            refusals.push(Refusal {
                node: i,
                reason: NOT_PREVIEWABLE,
            });
            continue;
        };
        let value = text(i);
        if value.contains("//") {
            refusals.push(Refusal {
                node: i,
                reason: COMMENT,
            });
            continue;
        }
        if has_side_effects(i) {
            refusals.push(Refusal {
                node: i,
                reason: SIDE_EFFECTS,
            });
            continue;
        }
        let shared = statement_of(block, start).is_some_and(|s| {
            nodes[s].kind == "local_declaration"
                && children[s]
                    .first()
                    .is_some_and(|&list| children[list].len() > 1)
        });
        if shared {
            refusals.push(Refusal {
                node: i,
                reason: SHARED_DECLARATION,
            });
            continue;
        }
        let value = value.replace(['\r', '\n'], " ");
        add(
            i,
            start,
            socket.ty,
            value,
            block != body,
            in_loop(i),
            &mut selectors,
        )?;
    }

    // Every explicitly requested node gets an answer: a selector or a reason.
    if let Some(wanted) = &wanted {
        for (i, n) in nodes.iter().enumerate() {
            if wanted.contains(n.id.as_str())
                && !selectors.iter().any(|s: &Selector| s.node == i)
                && !refusals.iter().any(|r: &Refusal| r.node == i)
            {
                refusals.push(Refusal {
                    node: i,
                    reason: if inside(i) { NOT_PREVIEWABLE } else { OUTSIDE },
                });
            }
        }
    }

    // Every return in effect() falls back to the no-value pattern while a
    // probe is selected, so branch-only values never show the final color.
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        if n.kind != "return_statement" || !inside(i) {
            continue;
        }
        let probes = inserts.remove(&n.bytes.start).unwrap_or_default().concat();
        // The finished color passes through unchanged unless the preview
        // shows one channel or a signed range. Wrapping in place keeps lines.
        let statement = text(i);
        let shown = statement
            .strip_prefix("return")
            .and_then(|rest| rest.strip_suffix(';'))
            .filter(|value| !value.trim().is_empty())
            .map_or_else(
                || statement.to_string(),
                |value| format!("return tuaProbe_final({value});"),
            );
        edits.push((
            n.bytes.clone(),
            format!("{{ {probes}if (tuaProbe >= 0) return tuaProbe_none(); {shown} }}"),
        ));
    }
    for (at, probes) in inserts {
        edits.push((at..at, probes.concat()));
    }
    edits.push((
        nodes[effect].bytes.start..nodes[effect].bytes.start,
        PRELUDE.to_owned(),
    ));
    edits.sort_by_key(|(range, _)| std::cmp::Reverse((range.start, range.end)));
    let mut instrumented = source.to_owned();
    for (range, replacement) in edits {
        instrumented.replace_range(range, &replacement);
    }

    let language = if source.trim_start().starts_with("#pragma language glsl3") {
        "glsl3"
    } else {
        "glsl1"
    };
    let units = shader_compile_units(&instrumented, ShaderTarget::Gles).map_err(|_| NO_PIXEL)?;
    let unit = |stage: ShaderStage| {
        units
            .iter()
            .find(|u| u.stage == stage)
            .map(|u| u.source.clone())
    };
    let pixel = unit(ShaderStage::Pixel).ok_or(NO_PIXEL)?;
    let vertex = match unit(ShaderStage::Vertex) {
        Some(vertex) => vertex,
        None => {
            let default = if language == "glsl3" {
                format!("#pragma language glsl3\n{DEFAULT_VERTEX}")
            } else {
                DEFAULT_VERTEX.to_owned()
            };
            shader_compile_units(&default, ShaderTarget::Gles)
                .ok()
                .and_then(|units| units.into_iter().next())
                .map(|u| u.source)
                .ok_or(NO_PIXEL)?
        }
    };
    Ok(Probe {
        language,
        source: instrumented,
        pixel,
        vertex,
        selectors,
        refusals,
        inputs,
    })
}

#[cfg(test)]
mod tests;
