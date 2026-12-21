//! Preview probes: one instrumented copy of the shader that can paint any
//! previewable value, selected at draw time by the `tuaProbe` uniform.
//!
//! Instrumentation only inserts text on existing lines, so the user's line
//! numbers survive LÖVE's `#line 1 1` marker. Every inserted value is copied
//! from an exact byte range and evaluated where its statement would run.
use super::{sockets, wires, ShaderGraph};
use crate::shader_validation::{
    shader_compile_units, shader_desktop_units, ShaderCompileUnit, ShaderStage, ShaderTarget,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod desktop;
mod pitfalls;
mod screen;
mod tint;
pub(super) use desktop::portable;
pub(super) use pitfalls::find as find_pitfalls;
pub use pitfalls::{Divides, Unset};
pub use screen::ScreenSize;
pub(super) use tint::find as find_tint;
pub use tint::Tint;

/// Upper bound on instrumented values in one program. Larger requests must
/// name the nodes they show.
const MAX_SELECTORS: usize = 256;
/// Literals one request can turn into uniforms: a vector field and spares.
const MAX_LITERALS: usize = 8;
/// LÖVE draws a pixel-only shader with this vertex stage.
const DEFAULT_VERTEX: &str =
    "vec4 position(mat4 clipSpaceFromLocal, vec4 localPosition) { return clipSpaceFromLocal * localPosition; }\n";
/// LÖVE's headers end with this line, so user code starts at line 1.
const MARKER: &str = "#line 1 1\n";
/// Uniforms and painters shared by every probe. It joins LÖVE's header in each
/// unit the user's source compiles into, so helpers shared by both stages
/// compile wherever the user's `#ifdef` blocks put them. Explicit `mediump`
/// keeps uniform precision equal across GLES stages.
///
/// Values outside `vec4 effect()` are recorded by `tuaProbe_take`, and a value
/// that calls helpers by `tuaProbe_at`, around the author's own expression.
/// Neither branches. Copying such a value into a branch instead multiplies the
/// shader at every level of calls, and drivers inline every call: one noise
/// shader with 146 values took over 40 seconds to compile, and now takes two.
///
/// `tuaProbe = -2` draws the line that first read past the end of an array, as
/// `red + green * 256`.
const PRELUDE: &str = "uniform mediump int tuaProbe; uniform mediump int tuaProbeChannel; uniform mediump float tuaProbeSigned; uniform mediump float tuaProbeRange; \
uniform mediump int tuaProbeSite; vec4 tuaProbe_value = vec4(0.0); float tuaProbe_seen = 0.0; bool tuaProbe_drawn = false; int tuaProbe_site = -1; \
vec4 tuaProbe_paint(vec4 c) { if (any(notEqual(c, c)) || any(greaterThan(abs(c), vec4(65000.0)))) return vec4(1.0, 0.0, 1.0, 1.0); \
if (tuaProbeRange > 0.5) { if (any(greaterThan(c, vec4(1.0)))) return vec4(1.0, 0.45, 0.0, 1.0); if (any(lessThan(c, vec4(0.0)))) return vec4(0.0, 0.55, 1.0, 1.0); } \
if (tuaProbeChannel > 0) { float v = tuaProbeChannel == 1 ? c.r : tuaProbeChannel == 2 ? c.g : tuaProbeChannel == 3 ? c.b : c.a; c = vec4(vec3(v), 1.0); } \
if (tuaProbeSigned > 0.5) c.rgb = c.rgb * 0.5 + 0.5; return c; } \
vec4 tuaProbe_raw(float v) { return vec4(vec3(v), 1.0); } \
vec4 tuaProbe_raw(vec2 v) { return vec4(v, 0.0, 1.0); } \
vec4 tuaProbe_raw(vec3 v) { return vec4(v, 1.0); } \
vec4 tuaProbe_raw(vec4 v) { return v; } \
vec4 tuaProbe_raw(bool v) { return tuaProbe_raw(v ? 1.0 : 0.0); } \
vec4 tuaProbe_raw(int v) { return tuaProbe_raw(float(v)); } \
vec4 tuaProbe_raw(sampler2D v) { return Texel(v, VaryingTexCoord.st); } \
int tuaProbe_outside = 0; \
int tuaProbe_index(int i, int n, int line) { if (tuaProbe_outside == 0 && (i < 0 || i >= n)) tuaProbe_outside = line; return i; } \
vec4 tuaProbe_final(vec4 c) { \
if (tuaProbe == -2) return vec4(mod(float(tuaProbe_outside), 256.0) / 255.0, floor(float(tuaProbe_outside) / 256.0) / 255.0, 0.0, 1.0); \
return (tuaProbeChannel > 0 || tuaProbeSigned > 0.5 || tuaProbeRange > 0.5) ? tuaProbe_paint(c) : c; } \
vec4 tuaProbe_none() { float s = mod(floor((VaryingTexCoord.x + VaryingTexCoord.y) * 12.0), 2.0); return vec4(vec3(0.22 + 0.12 * s), 1.0); } \
vec4 tuaProbe_shown() { return tuaProbe_seen > 0.5 ? tuaProbe_paint(tuaProbe_value) : tuaProbe_none(); } \
bool tuaProbe_here() { return tuaProbeSite < 0 || tuaProbe_site == tuaProbeSite; } \
void tuaProbe_take(int k, bool here, vec4 v) { float c = float(tuaProbe == k) * float(here) * (1.0 - tuaProbe_seen); \
tuaProbe_value += c > 0.5 ? v : vec4(0.0); tuaProbe_seen += c; } \
LOVE_HIGHP_OR_MEDIUMP float tuaProbe_at(int k, bool here, LOVE_HIGHP_OR_MEDIUMP float v) { tuaProbe_take(k, here, tuaProbe_raw(v)); return v; } \
LOVE_HIGHP_OR_MEDIUMP vec2 tuaProbe_at(int k, bool here, LOVE_HIGHP_OR_MEDIUMP vec2 v) { tuaProbe_take(k, here, tuaProbe_raw(v)); return v; } \
LOVE_HIGHP_OR_MEDIUMP vec3 tuaProbe_at(int k, bool here, LOVE_HIGHP_OR_MEDIUMP vec3 v) { tuaProbe_take(k, here, tuaProbe_raw(v)); return v; } \
LOVE_HIGHP_OR_MEDIUMP vec4 tuaProbe_at(int k, bool here, LOVE_HIGHP_OR_MEDIUMP vec4 v) { tuaProbe_take(k, here, tuaProbe_raw(v)); return v; } \
LOVE_HIGHP_OR_MEDIUMP int tuaProbe_at(int k, bool here, LOVE_HIGHP_OR_MEDIUMP int v) { tuaProbe_take(k, here, tuaProbe_raw(v)); return v; } \
bool tuaProbe_at(int k, bool here, bool v) { tuaProbe_take(k, here, tuaProbe_raw(v)); return v; } ";
/// Follows `PRELUDE` when the shader defines position(). Vertex values reach
/// the pixel stage unpainted, so channels, ranges and NaN checks apply to what
/// is drawn. `tuaProbeStage` is 0 for the pixel program, 1 for the captured
/// vertex value and 2 for the lines of a preview mesh. The guards matter
/// because an unguarded position() also compiles into the pixel stage, which
/// cannot write varyings.
const STAGE_PRELUDE: &str = "uniform mediump int tuaProbeStage; varying vec4 tuaProbe_vertex; varying float tuaProbe_vertexSeen;
#ifdef VERTEX
void tuaProbe_pass() { tuaProbe_vertex = tuaProbe_value; tuaProbe_vertexSeen = tuaProbe_seen; }
vec4 tuaProbe_stageColor() { return vec4(0.0); }
#else
void tuaProbe_pass() {}
vec4 tuaProbe_stageColor() { if (tuaProbeStage == 2) return vec4(0.3, 0.75, 1.0, 1.0); \
return tuaProbe_vertexSeen > 0.999 ? tuaProbe_paint(tuaProbe_vertex) : tuaProbe_none(); }
#endif
";

/// Follows the preludes for `void effect()`, which writes its color instead of
/// returning it. LÖVE's main() calls this after effect().
const FINISH: &str = "void tuaProbe_finish() { if (tuaProbe_drawn) return; tuaProbe_canvas(); \
if (tuaProbe >= 0) love_PixelColor = tuaProbe_shown(); \
else love_PixelColor = tuaProbe_final(love_PixelColor); }
";
/// The pixel stage's part of a `void effect()` shader. A preview has one
/// canvas, so the chosen one takes the place of the first. GLSL ES needs a
/// constant index for each. Two or more canvases always need GLSL ES 3.00.
fn finish(canvases: usize) -> String {
    let choose: String = (1..canvases)
        .map(|i| format!("if (tuaProbeCanvas == {i}) love_PixelColor = love_Canvases[{i}]; "))
        .collect();
    format!(
        "#ifdef PIXEL\nuniform mediump int tuaProbeCanvas;\n#if __VERSION__ >= 300\n\
         void tuaProbe_canvas() {{ {choose}}}\n#else\nvoid tuaProbe_canvas() {{}}\n#endif\n{FINISH}#endif\n"
    )
}

/// What LÖVE's default pixel stage does, for shaders with only position().
const DEFAULT_EFFECT: &str =
    "\nvec4 effect(vec4 color, Image image, vec2 uv, vec2 screen) { return Texel(image, uv) * color; }\n";

pub const NO_PIXEL: &str = "Add an effect() or position() function to preview this shader.";
pub const SIGNATURE: &str = "Write effect() as vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen) or void effect() to preview this shader.";
pub const AMBIGUOUS: &str =
    "This shader defines effect() more than once. Choose one configuration in GLSL.";
pub const CONDITIONAL_EFFECT: &str = "effect() is inside a conditional block that previews cannot read. Keep one effect(), unguarded or inside #ifdef PIXEL.";
pub const CONDITIONAL_POSITION: &str = "position() is inside a conditional block that previews cannot read. Keep one position(), unguarded or inside #ifdef VERTEX.";
pub const INCOMPLETE: &str = "Finish the GLSL to preview it.";
pub const RESERVED: &str = "Names starting with tuaProbe are reserved for previews.";
pub const SIDE_EFFECTS: &str =
    "This value changes state when evaluated. Preview a value without assignments.";
pub const SHARED_DECLARATION: &str =
    "Values in a declaration with several names cannot be previewed yet.";
pub const COMMENT: &str = "Remove the line comment inside this value to preview it.";
pub const OUTSIDE: &str = "Only values in effect(), position() and their helpers are previewed.";
pub const POSITIONS: &str =
    "This shader defines position() more than once. Choose one configuration in GLSL.";
pub const NOT_PREVIEWABLE: &str = "This value is not inside a previewable statement.";
pub const INCLUDES: &str = "Previews of shaders with #include are not supported yet.";
pub const TOO_MANY: &str = "Too many previews in one request. Show fewer at once.";

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProbeOptions {
    /// Graph node ids to instrument. All previewable values when absent.
    #[serde(default)]
    pub nodes: Option<Vec<String>>,
    /// Float literals to read from uniforms, so a preview can follow a value
    /// being dragged without compiling. Empty keeps the authored constants,
    /// which compilers may fold differently (`pow(x, 2.0)` of a negative x).
    /// Name the number of `vec3(1.0)` three times to change its channels apart.
    #[serde(default)]
    pub tune: Vec<String>,
}

#[derive(Serialize)]
pub struct Probe {
    pub language: &'static str,
    /// The instrumented user source, line for line with the original. It
    /// needs `PRELUDE`, which the units carry in their header.
    pub source: String,
    /// LÖVE 11.5 GLES units, exactly as LÖVE wraps them on mobile and web.
    pub pixel: String,
    pub vertex: String,
    /// The same program as desktop LÖVE reads it, for shaders that the units
    /// above reject. It always needs GLSL ES 3.00.
    pub desktop: Option<Program>,
    /// Whether `portable_edit` has changes to offer.
    pub portable: bool,
    pub selectors: Vec<Selector>,
    pub refusals: Vec<Refusal>,
    /// position() definitions that have no previews, and why.
    pub hidden: Vec<Refusal>,
    pub inputs: Vec<RuntimeInput>,
    /// Variables the shader reads before it sets them.
    pub unset: Vec<Unset>,
    /// Set when the shader draws the sprite but ignores setColor.
    pub tint: Option<Tint>,
    /// Inputs that only repeat the screen size, which LÖVE already has.
    pub screen_size: Vec<ScreenSize>,
    /// How many canvases `void effect()` writes, when it names them.
    pub canvases: usize,
    /// Calls to helpers, numbered for `tuaProbeSite`.
    pub sites: Vec<Site>,
    /// Requested literals that became uniforms. Others stay constants.
    pub literals: Vec<TunedLiteral>,
}

/// A shader's own GLES units, without probes, to check that it compiles.
pub fn mobile_units(source: &str) -> Option<Program> {
    let units = shader_compile_units(source, ShaderTarget::Gles).ok()?;
    let unit = |stage: ShaderStage, default: &str| {
        let found = units.iter().find(|u| u.stage == stage);
        match found {
            Some(unit) => Some(unit.source.clone()),
            None => {
                let default = if modern(source) {
                    format!("#pragma language glsl3\n{default}")
                } else {
                    default.to_owned()
                };
                let units = shader_compile_units(&default, ShaderTarget::Gles).ok()?;
                Some(units.into_iter().next()?.source)
            }
        }
    };
    Some(Program {
        pixel: unit(ShaderStage::Pixel, DEFAULT_EFFECT.trim_start())?,
        vertex: unit(ShaderStage::Vertex, DEFAULT_VERTEX)?,
    })
}

fn modern(source: &str) -> bool {
    source.trim_start().starts_with("#pragma language glsl3")
}

/// One program. In `Probe::desktop`, LÖVE's own header for GLSL 3.30, which
/// compiles older shaders on desktop, with whole numbers converted to floats.
#[derive(Serialize)]
pub struct Program {
    pub pixel: String,
    pub vertex: String,
}

/// A float literal read from a uniform while its value is being edited.
#[derive(Serialize)]
pub struct TunedLiteral {
    pub node: usize,
    /// The uniform that replaces the literal. One number that fills a whole
    /// vector has a uniform for each channel, in order.
    pub name: String,
    /// The authored value.
    pub value: f32,
}

/// One call from effect() to a helper, or from position() to a helper that
/// effect() does not run.
#[derive(Serialize)]
pub struct Site {
    /// The call node.
    pub node: usize,
    /// Definition nodes of the called helper, then the helpers it calls.
    /// All of them run during this call, so it can capture their values.
    pub helpers: Vec<usize>,
    pub site: usize,
}

#[derive(Serialize)]
pub struct Selector {
    pub node: usize,
    pub index: usize,
    #[serde(rename = "type")]
    pub ty: &'static str,
    /// Inside a conditional block: other pixels show the no-value pattern.
    pub branch: bool,
    /// Inside a helper function: the value is captured at a call site of
    /// that helper, the first one that runs unless `tuaProbeSite` names one.
    pub helper: Option<usize>,
    /// "vertex" values are computed at each vertex and drawn with
    /// `tuaProbeStage` 1; "pixel" values at each pixel.
    pub stage: &'static str,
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
    /// The value its declaration gives it, until the game sends another.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Vec<f32>>,
    /// The first place that divides by it, where 0 has no defined result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub divides: Option<Divides>,
}

fn previewable(ty: &str) -> bool {
    matches!(
        ty,
        "float" | "vec2" | "vec3" | "vec4" | "bool" | "int" | "Image"
    )
}

pub fn probe(
    source: &str,
    graph: &ShaderGraph,
    options: &ProbeOptions,
) -> Result<Probe, &'static str> {
    instrument(source, graph, options, false)
}

/// How a value outside `vec4 effect()` is recorded.
enum Capture {
    /// Just before its statement.
    Before,
    /// Just before its statement, but only for the preview that shows it:
    /// reading an image or running a helper once more costs time.
    Chosen,
    /// Around the expression itself.
    Around(std::ops::Range<usize>),
}

/// `added` says that `source` ends with `DEFAULT_EFFECT`. LÖVE then compiles
/// the author's code in the vertex stage only.
fn instrument(
    source: &str,
    graph: &ShaderGraph,
    options: &ProbeOptions,
    added: bool,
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
            if (0..nodes.len()).any(|i| wires::entry(source, graph, i) == Some("effect")) {
                CONDITIONAL_EFFECT
            } else if nodes.iter().any(|n| {
                n.function
                    .as_ref()
                    .is_some_and(|f| sockets::stage(f) == "vertex")
            }) {
                // Added after the last node, so every index and id stays.
                let complete = format!("{source}{DEFAULT_EFFECT}");
                let graph = super::shader_graph(&complete, None)?;
                return instrument(&complete, &graph, options, true);
            } else {
                NO_PIXEL
            }
        } else {
            AMBIGUOUS
        });
    };
    let effect = *effect;
    let function = nodes[effect].function.as_ref().unwrap();
    // `void effect()` writes love_PixelColor or love_Canvases.
    let writes = function.output.as_deref() == Some("void") && function.inputs.is_empty();
    if sockets::stage(function) != "pixel" && !writes {
        return Err(SIGNATURE);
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
    // A function definition's body block, if it has one.
    let body_of = |f: usize| {
        children[f]
            .last()
            .copied()
            .filter(|&b| nodes[b].kind == "compound_statement")
    };
    let is_helper = |f: usize| {
        f != effect
            && nodes[f]
                .function
                .as_ref()
                .is_some_and(|func| sockets::stage(func) == "helper")
            && body_of(f).is_some()
    };
    // The function whose body contains `i`.
    let owner = |i: usize| {
        let mut current = nodes[i].parent;
        while let Some(c) = current {
            if nodes[c].function.is_some() {
                return Some(c);
            }
            current = nodes[c].parent;
        }
        None
    };
    // `start` and the helpers it calls, directly or through others.
    let reached = |start: usize| {
        let mut found = vec![start];
        let mut next = 0;
        while let Some(&function) = found.get(next) {
            next += 1;
            for (i, n) in nodes.iter().enumerate() {
                if let Some(h) = n.callee.filter(|&h| is_helper(h)) {
                    if !found.contains(&h) && owner(i) == Some(function) {
                        found.push(h);
                    }
                }
            }
        }
        found
    };
    let positions: Vec<usize> = nodes
        .iter()
        .enumerate()
        .filter(|(i, n)| {
            n.function
                .as_ref()
                .is_some_and(|f| sockets::stage(f) == "vertex")
                && body_of(*i).is_some()
        })
        .map(|(i, _)| i)
        .collect();
    let position = match positions.as_slice() {
        [position] => Some(*position),
        _ => None,
    };
    let hidden = (0..nodes.len())
        .filter(|&i| wires::entry(source, graph, i) == Some("position"))
        .filter_map(|node| {
            let reason = if nodes[node].function.is_none() {
                CONDITIONAL_POSITION
            } else if positions.len() > 1 {
                POSITIONS
            } else {
                return None;
            };
            Some(Refusal { node, reason })
        })
        .collect();
    // position() and the helpers only it runs compute values per vertex.
    // Helpers effect() also runs show their pixel calls.
    let in_effect = reached(effect);
    let per_vertex: BTreeSet<usize> = positions
        .iter()
        .flat_map(|&i| reached(i))
        .filter(|f| !in_effect.contains(f))
        .collect();
    let captures = |f: usize| {
        position == Some(f) || (is_helper(f) && (position.is_some() || !per_vertex.contains(&f)))
    };
    // Values outside effect() are instrumented only when requested by id, so
    // a probe of "every value" stays within effect() and MAX_SELECTORS.
    let others_wanted = options.nodes.is_some();
    let in_scope =
        |i: usize| owner(i).is_some_and(|f| f == effect || (captures(f) && others_wanted));
    // Why a requested node outside the previewable scope has no preview.
    let outside_reason = |i: usize| {
        if position.is_none() && owner(i).is_some_and(|f| per_vertex.contains(&f)) {
            POSITIONS
        } else {
            OUTSIDE
        }
    };
    // Calls from effect(), then calls from position() to helpers only it runs,
    // each in source order. A helper both stages run shows its pixel calls.
    let mut sites = Vec::new();
    for vertex in [false, true] {
        for (i, n) in nodes.iter().enumerate() {
            let Some(h) = n.callee.filter(|&h| is_helper(h)) else {
                continue;
            };
            // Nor does it have one for arrays.
            if text(h).split('(').next().unwrap_or_default().contains('[') {
                continue;
            }
            let numbered = if vertex {
                position.is_some() && owner(i) == position && per_vertex.contains(&h)
            } else {
                inside(i)
            };
            if numbered {
                sites.push(Site {
                    node: i,
                    helpers: reached(h),
                    site: sites.len(),
                });
            }
        }
    }

    let wanted: Option<BTreeSet<&str>> = options
        .nodes
        .as_ref()
        .map(|ids| ids.iter().map(String::as_str).collect());
    let requested = |i: usize| {
        wanted
            .as_ref()
            .is_none_or(|w| w.contains(nodes[i].id.as_str()))
    };

    // Requested float literals become uniforms. GLSL needs constants in loop
    // headers and const initializers, so those keep their authored value.
    // `vec3(1, 0, 0)` converts whole numbers, so a float uniform fits there.
    let in_vector = |i: usize| {
        let Some(list) = nodes[i]
            .parent
            .filter(|&p| nodes[p].kind == "argument_list")
        else {
            return false;
        };
        wires::scalar(text(i)) == Some("int")
            && nodes[list].parent.is_some_and(|call| {
                children[call]
                    .first()
                    .is_some_and(|&name| matches!(text(name), "vec2" | "vec3" | "vec4"))
            })
    };
    // How many channels the number alone in `vec3(1.0)` fills.
    let lanes = |i: usize| {
        let Some(list) = nodes[i]
            .parent
            .filter(|&p| nodes[p].kind == "argument_list")
        else {
            return 1;
        };
        let alone = children[list]
            .iter()
            .filter(|&&c| nodes[c].kind != "comment")
            .count()
            == 1;
        let name = nodes[list].parent.and_then(|call| children[call].first());
        match name.map(|&name| text(name)) {
            Some("vec3") if alone => 3,
            Some("vec4") if alone => 4,
            _ => 1,
        }
    };
    let tunable = |i: usize| {
        let n = &nodes[i];
        let in_function = owner(i).is_some_and(|f| {
            f == effect
                || is_helper(f)
                || nodes[f]
                    .function
                    .as_ref()
                    .is_some_and(|func| sockets::stage(func) == "vertex")
        });
        if !n.numeric
            || n.parent.is_some_and(|p| nodes[p].numeric)
            || !(wires::scalar(text(i)) == Some("float") || in_vector(i))
            || !in_function
        {
            return None;
        }
        let mut current = i;
        while let Some(p) = nodes[current].parent {
            let parent = &nodes[p];
            if parent.function.is_some() {
                break;
            }
            let body =
                nodes[current].kind.ends_with("statement") && children[p].last() == Some(&current);
            let constant = match parent.kind {
                "for_statement" | "while_statement" => !body,
                "do_statement" => nodes[current].kind != "compound_statement",
                "local_declaration" | "declaration" => text(p)
                    .split('=')
                    .next()
                    .unwrap_or_default()
                    .split_whitespace()
                    .any(|word| word == "const"),
                _ => parent.macro_invocation || parent.kind.starts_with("preproc_def"),
            };
            if constant {
                return None;
            }
            current = p;
        }
        text(i)
            .strip_suffix(['f', 'F'])
            .unwrap_or(text(i))
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
    };
    let literals: Vec<TunedLiteral> = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| options.tune.contains(&n.id))
        .filter_map(|(i, _)| Some((i, tunable(i)?)))
        // `vec3(1.0)` asks for its number once per channel.
        .flat_map(|(i, value)| {
            let asked = options.tune.iter().filter(|id| **id == nodes[i].id).count();
            std::iter::repeat_n((i, value), if lanes(i) == asked { asked } else { 1 })
        })
        .take(MAX_LITERALS)
        .enumerate()
        .map(|(k, (node, value))| TunedLiteral {
            node,
            name: format!("tuaProbeK{k}"),
            value,
        })
        .collect();
    // Edits that read each tuned literal inside `range` from its uniform, in
    // source order. Parentheses keep the name apart from adjacent tokens.
    let tuned = |range: &std::ops::Range<usize>| {
        literals
            .chunk_by(|a, b| a.node == b.node)
            .map(|same| {
                let names: Vec<_> = same.iter().map(|l| format!("({})", l.name)).collect();
                (nodes[same[0].node].bytes.clone(), names.join(", "))
            })
            .filter(|(at, _)| range.start <= at.start && at.end <= range.end)
            .collect::<Vec<_>>()
    };

    let mut selectors = Vec::new();
    let mut refusals = Vec::new();
    let mut inserts: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut seen: BTreeMap<(usize, String), usize> = BTreeMap::new();
    // Text around a range of the source: where it opens and closes.
    let mut wraps: Vec<(std::ops::Range<usize>, String, String)> = Vec::new();
    let body_start = nodes[body].bytes.start + 1;
    if position.is_some() {
        inserts
            .entry(body_start)
            .or_default()
            .push(if writes {
                "if (tuaProbeStage > 0) { love_PixelColor = tuaProbe_stageColor(); tuaProbe_drawn = true; return; } ".into()
            } else {
                "if (tuaProbeStage > 0) return tuaProbe_stageColor(); ".into()
            });
    }
    let mut add = |node: usize,
                   at: usize,
                   ty: &'static str,
                   value: String,
                   branch: bool,
                   in_loop: bool,
                   function: usize,
                   capture: Capture,
                   selectors: &mut Vec<Selector>|
     -> Result<(), &'static str> {
        let vertex = per_vertex.contains(&function);
        let helper = (function != effect && position != Some(function)).then_some(function);
        let key = (at, format!("{ty}:{value}"));
        let index = match seen.get(&key) {
            Some(&index) => index,
            None => {
                let index = seen.len();
                if index >= MAX_SELECTORS {
                    return Err(TOO_MANY);
                }
                seen.insert(key, index);
                // Only vec4 effect() can return the value. Elsewhere its first
                // evaluation is captured, in helpers at the chosen call site.
                let here = if helper.is_some() {
                    "tuaProbe_here()"
                } else {
                    "true"
                };
                if function == effect && !writes {
                    inserts.entry(at).or_default().push(format!(
                        "if (tuaProbe == {index}) return tuaProbe_paint(tuaProbe_raw({value})); "
                    ));
                } else if let Capture::Around(range) = capture {
                    wraps.push((range, format!("tuaProbe_at({index}, {here}, "), ")".into()));
                } else {
                    let guard = if ty == "Image" || matches!(capture, Capture::Chosen) {
                        format!("if (tuaProbe == {index} && tuaProbe_seen < 0.5) ")
                    } else {
                        String::new()
                    };
                    inserts.entry(at).or_default().push(format!(
                        "{guard}tuaProbe_take({index}, {here}, tuaProbe_raw({value})); "
                    ));
                }
                index
            }
        };
        selectors.push(Selector {
            node,
            index,
            ty,
            branch,
            helper,
            stage: if vertex { "vertex" } else { "pixel" },
            in_loop,
        });
        Ok(())
    };

    // Parameters and runtime inputs show their value on entry.
    let parameters: BTreeSet<&str> = function.inputs.iter().map(String::as_str).collect();
    let mut inputs: Vec<RuntimeInput> = Vec::new();
    let (unset, divides) = pitfalls::find(source);
    for declared in desktop::declared(source) {
        let node = nodes
            .iter()
            .position(|n| n.kind == "declaration" && n.bytes == declared.bytes);
        let (Some(node), Some(ty)) = (node, sockets::ty(&declared.ty).filter(|t| previewable(t)))
        else {
            continue;
        };
        if !inputs.iter().any(|input| input.name == declared.name) {
            let divides = divides.get(&declared.name).cloned();
            inputs.push(RuntimeInput {
                node,
                name: declared.name,
                ty,
                external: declared.external,
                default: declared.default,
                divides,
            });
        }
    }
    for (i, n) in nodes.iter().enumerate() {
        if let Some(u) = &n.uniform {
            let Some(ty) = sockets::ty(&u.ty).filter(|t| previewable(t)) else {
                continue;
            };
            // Declared inside #ifdef VERTEX, it exists only in that stage. One
            // that only position() reads stays there too: a pixel read would
            // make GLES compare its precision in both stages.
            let read_by = |functions: &dyn Fn(usize) -> bool| {
                nodes.iter().enumerate().any(|(j, other)| {
                    other.kind == "identifier"
                        && text(j) == u.name
                        && owner(j).is_some_and(functions)
                })
            };
            let vertex_only = added
                || position.is_some()
                    && !read_by(&|f| in_effect.contains(&f))
                    && read_by(&|f| per_vertex.contains(&f));
            let vertex = vertex_only
                || n.parent.is_some_and(|p| {
                    text(p)
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .contains("VERTEX")
                });
            let (function, start) = match position {
                Some(position) if vertex && others_wanted => {
                    let body = body_of(position).unwrap();
                    (position, nodes[body].bytes.start + 1)
                }
                _ if vertex => continue,
                _ => (effect, body_start),
            };
            if requested(i) && !parameters.contains(u.name.as_str()) {
                add(
                    i,
                    start,
                    ty,
                    u.name.clone(),
                    false,
                    false,
                    function,
                    Capture::Before,
                    &mut selectors,
                )?;
            }
        } else if n.kind == "parameter_declaration" && requested(i) {
            // Effect parameters show on entry; others are captured on entry,
            // in helpers at the chosen call site.
            let Some(socket) = n.socket.filter(|s| previewable(s.ty)) else {
                continue;
            };
            if socket.owner != effect && !(captures(socket.owner) && others_wanted) {
                continue;
            }
            let Some(start) = body_of(socket.owner).map(|b| nodes[b].bytes.start + 1) else {
                continue;
            };
            if let Some(&name) = children[i]
                .last()
                .filter(|&&name| nodes[name].kind == "identifier")
            {
                add(
                    i,
                    start,
                    socket.ty,
                    text(name).to_owned(),
                    false,
                    false,
                    socket.owner,
                    Capture::Before,
                    &mut selectors,
                )?;
            }
        }
    }

    let in_loop = |mut i: usize| {
        while let Some(p) = nodes[i].parent {
            if nodes[p].function.is_some() {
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
    let mutating = if graph.lock.is_none() {
        BTreeSet::new()
    } else {
        super::macros::mutating(&super::directives::uncommented(source))
    };
    let has_side_effects = |root: usize| {
        let range = nodes[root].bytes.clone();
        nodes.iter().any(|n| {
            (matches!(n.kind, "assignment_expression" | "update_expression")
                || n.macro_invocation
                    && mutating.contains(super::macros::name(&source[n.bytes.clone()])))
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

    // A value that calls helpers is recorded where it is computed, unless `?:`,
    // `&&` or `||` may skip it.
    let capture = |i: usize, block: usize| {
        let range = &nodes[i].bytes;
        let within =
            |n: &super::GraphNode| range.start <= n.bytes.start && n.bytes.end <= range.end;
        if nodes.iter().any(|n| within(n) && n.macro_invocation) {
            return Capture::Chosen;
        }
        if !nodes
            .iter()
            .any(|n| within(n) && n.callee.is_some_and(is_helper))
        {
            return Capture::Before;
        }
        let mut current = i;
        while let Some(p) = nodes[current].parent.filter(|&p| p != block) {
            let skips = match nodes[p].kind {
                "conditional_expression" => true,
                "binary_expression" => {
                    matches!(nodes[p].operator.as_deref(), Some("&&" | "||" | "^^"))
                }
                _ => false,
            };
            if skips && children[p].first() != Some(&current) {
                return Capture::Chosen;
            }
            current = p;
        }
        Capture::Around(range.clone())
    };
    for (i, n) in nodes.iter().enumerate() {
        if !requested(i) {
            continue;
        }
        if !in_scope(i) {
            // Requested values elsewhere explain why they have no preview.
            if wanted.is_some() && n.socket.is_some_and(|s| previewable(s.ty)) {
                refusals.push(Refusal {
                    node: i,
                    reason: outside_reason(i),
                });
            }
            continue;
        }
        let function = owner(i).unwrap();
        let own_body = body_of(function).unwrap_or(body);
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
            // An array has no single value to show.
            let array = source[nodes[name].bytes.end..nodes[*declarator].bytes.end]
                .trim_start()
                .starts_with('[');
            if !previewable(ty) || array {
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
                block != own_body,
                in_loop(i),
                function,
                Capture::Before,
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
        if socket.owner != function || (function == effect && socket.stage != "pixel" && !writes) {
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
        let mut value = value.to_owned();
        for (at, name) in tuned(&n.bytes).into_iter().rev() {
            value.replace_range(at.start - n.bytes.start..at.end - n.bytes.start, &name);
        }
        let value = value.replace(['\r', '\n'], " ");
        add(
            i,
            start,
            socket.ty,
            value,
            block != own_body,
            in_loop(i),
            function,
            capture(i, block),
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
                    reason: if in_scope(i) {
                        NOT_PREVIEWABLE
                    } else {
                        outside_reason(i)
                    },
                });
            }
        }
    }

    // Every return in effect() falls back to the no-value pattern while a
    // probe is selected, so branch-only values never show the final color.
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    // `(tuaProbe_site = n, call)` around each numbered call to a helper, as two
    // insertions so nested calls keep their offsets.
    for s in &sites {
        let call = &nodes[s.node].bytes;
        // GLSL ES 3.00 has no comma operator for void, so a call that is a
        // whole statement becomes a block.
        let statement = nodes[s.node]
            .parent
            .map(|p| &nodes[p])
            .filter(|p| p.kind.ends_with("statement") && p.kind != "return_statement")
            .filter(|p| p.bytes.start == call.start && source[call.end..p.bytes.end].trim() == ";");
        wraps.push(match statement {
            Some(statement) => (
                call.start..statement.bytes.end,
                format!("{{ tuaProbe_site = {}; ", s.site),
                " }".into(),
            ),
            None => (
                call.clone(),
                format!("(tuaProbe_site = {}, ", s.site),
                ")".into(),
            ),
        });
    }
    // Insertions in text order: at one offset, inner ranges close first and
    // outer ranges open first. A call's own mark stays inside its capture.
    let mut marks: Vec<(usize, bool, String)> = Vec::new();
    wraps.sort_by_key(|(at, _, _)| (at.start, std::cmp::Reverse(at.end)));
    for (at, open, _) in &wraps {
        marks.push((at.start, true, open.clone()));
    }
    wraps.reverse();
    wraps.sort_by_key(|(at, _, _)| (at.end, std::cmp::Reverse(at.start)));
    for (at, _, close) in wraps {
        marks.push((at.end, false, close));
    }
    marks.sort_by_key(|(at, open, _)| (*at, *open));
    let mut literal_edits = tuned(&(0..source.len()));
    for (i, n) in nodes.iter().enumerate() {
        let in_position = position.is_some() && owner(i) == position;
        if n.kind != "return_statement" || !(inside(i) && !writes || in_position) {
            continue;
        }
        let probes = inserts.remove(&n.bytes.start).unwrap_or_default().concat();
        // The finished color passes through unchanged unless the preview
        // shows one channel or a signed range. Wrapping in place keeps lines.
        // Helper calls inside the return keep their call-site markers, and
        // tuned literals keep their uniforms.
        let range = n.bytes.clone();
        let here = |at: usize, open: bool| {
            if open {
                range.start <= at && at < range.end
            } else {
                range.start < at && at <= range.end
            }
        };
        let mut inner: Vec<_> = marks
            .iter()
            .filter(|(at, open, _)| here(*at, *open))
            .map(|(at, _, mark)| (*at..*at, mark.clone()))
            .chain(tuned(&range))
            .collect();
        inner.sort_by_key(|(at, _)| (at.start, at.end));
        let mut marked = text(i).to_owned();
        for (at, replacement) in inner.iter().rev() {
            marked.replace_range(at.start - range.start..at.end - range.start, replacement);
        }
        marks.retain(|(at, open, _)| !here(*at, *open));
        literal_edits.retain(|(at, _)| !(range.start <= at.start && at.end <= range.end));
        let value = marked
            .strip_prefix("return")
            .and_then(|rest| rest.strip_suffix(';'))
            .filter(|value| !value.trim().is_empty());
        let captured = "if (tuaProbe >= 0) return tuaProbe_shown();";
        let calls = sites.iter().any(|s| {
            range.start <= nodes[s.node].bytes.start && nodes[s.node].bytes.end <= range.end
        });
        let shown = match value {
            // position() hands its capture to the pixel stage and returns the
            // authored value, so a preview mesh takes the shader's own shape.
            Some(value) if in_position => {
                format!("vec4 tuaProbe_result = {value}; tuaProbe_pass(); return tuaProbe_result;")
            }
            // Helpers called by the return run before their capture is read.
            Some(value) if calls => format!(
                "vec4 tuaProbe_result = {value}; {captured} return tuaProbe_final(tuaProbe_result);"
            ),
            Some(value) => format!("{captured} return tuaProbe_final({value});"),
            None => format!("{captured} {marked}"),
        };
        edits.push((n.bytes.clone(), format!("{{ {probes}{shown} }}")));
    }
    // Pushed before the probe inserts: at one offset the first applied ends
    // up rightmost, so a statement's probes stay before its call marker.
    for (at, _, mark) in marks.into_iter().rev() {
        edits.push((at..at, mark));
    }
    for (at, probes) in inserts {
        edits.push((at..at, probes.concat()));
    }
    edits.extend(literal_edits);
    // A tuned literal belongs to one function. Declaring its uniform there
    // reaches every unit that compiles the function, including under #ifdef.
    for literal in &literals {
        let at = nodes[owner(literal.node).unwrap_or(effect)].bytes.start;
        edits.push((at..at, format!("uniform mediump float {}; ", literal.name)));
    }
    edits.sort_by_key(|(range, _)| std::cmp::Reverse((range.start, range.end)));
    let mut instrumented = source.to_owned();
    for (range, replacement) in edits {
        instrumented.replace_range(range, &replacement);
    }

    let language = if modern(source) { "glsl3" } else { "glsl1" };
    let stages = if position.is_some() {
        STAGE_PRELUDE
    } else {
        ""
    };
    let canvases = nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| writes && n.kind == "subscript_expression")
        .filter_map(|(i, _)| {
            let index = text(i).strip_prefix("love_Canvases")?.trim_start();
            let index = index.strip_prefix('[')?.split(']').next()?;
            index.trim().parse::<usize>().ok().filter(|&i| i < 16)
        })
        .max()
        .map_or(0, |last| last + 1);
    // The pixel and vertex unit of `source`, with the probe's own uniforms.
    let pair = |source: &str, compile: &dyn Fn(&str) -> Option<Vec<ShaderCompileUnit>>| {
        let units = compile(source)?;
        let mut own = String::new();
        if source.contains("tuaProbe_step") {
            own += desktop::STEPS;
        }
        if source.contains("tuaProbe_start") {
            own += "void tuaProbe_start();\n";
        }
        own += PRELUDE;
        own += "\n";
        own += stages;
        if writes {
            own += &finish(canvases);
        }
        let unit = |stage: ShaderStage| {
            units.iter().find(|u| u.stage == stage).map(|u| {
                let mut unit = u.source.clone();
                let code = unit.len() - source.len();
                if added && stage == ShaderStage::Pixel {
                    // Keep only the effect() that this file added.
                    let start = source.rfind("vec4 effect(").unwrap_or(0);
                    let effect = source[start..]
                        .split("\nvoid tuaProbe_start()")
                        .next()
                        .unwrap_or_default()
                        .replace(" tuaProbe_start();", "");
                    unit.replace_range(code.., &effect);
                }
                unit.insert_str(code - MARKER.len(), &own);
                if writes {
                    unit = unit
                        .replacen(
                            "void effect();",
                            "void effect(); void tuaProbe_finish();",
                            1,
                        )
                        .replacen("\teffect();\n", "\teffect();\n\ttuaProbe_finish();\n", 1);
                }
                unit
            })
        };
        let vertex = match unit(ShaderStage::Vertex) {
            Some(vertex) => vertex,
            None => {
                let default = if language == "glsl3" {
                    format!("#pragma language glsl3\n{DEFAULT_VERTEX}")
                } else {
                    DEFAULT_VERTEX.to_owned()
                };
                compile(&default)?.into_iter().next()?.source
            }
        };
        Some((unit(ShaderStage::Pixel)?, vertex))
    };
    // GLSL ES 1.00 allows only loops that count to a constant.
    let limited = (language == "glsl3")
        .then(|| desktop::limited(&instrumented))
        .flatten();
    let (pixel, vertex) = pair(limited.as_deref().unwrap_or(&instrumented), &|source| {
        shader_compile_units(source, ShaderTarget::Gles).ok()
    })
    .ok_or(NO_PIXEL)?;
    let desktop = desktop::adapt(&instrumented)
        .and_then(|source| pair(&source, &|source| shader_desktop_units(source).ok()))
        .map(|(pixel, vertex)| Program { pixel, vertex });
    Ok(Probe {
        language,
        source: instrumented,
        pixel,
        vertex,
        desktop,
        portable: portable(source).is_some(),
        selectors,
        refusals,
        hidden,
        inputs,
        unset,
        tint: tint::find(source),
        screen_size: screen::find(source),
        canvases,
        sites,
        literals,
    })
}

#[cfg(test)]
mod tests;
