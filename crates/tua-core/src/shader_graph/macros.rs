use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
};

use glsl_lang_pp::processor::{
    event::Event,
    nodes::{Define, DefineObject},
    str::process,
    ProcessorState,
};
use tree_sitter::Node;

use super::ShaderGraphProject;
use crate::shader_validation::{shader_compile_units, ShaderTarget};

pub(super) fn has_includes(source: &str) -> bool {
    directives(source).any(|(directive, _)| directive == "include")
}

fn directives(source: &str) -> impl Iterator<Item = (&str, &str)> {
    source.lines().filter_map(|line| {
        let line = line.trim_start().strip_prefix('#')?.trim_start();
        let end = line
            .find(|ch: char| !ch.is_ascii_alphabetic())
            .unwrap_or(line.len());
        Some((&line[..end], line[end..].trim_start()))
    })
}

pub(super) fn name(text: &str) -> &str {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .next()
        .unwrap_or_default()
}

/// Whether types can be read from the source beside its directives. An include
/// can define anything, and redefining a stage or a type changes the syntax.
pub(super) fn readable(source: &str) -> bool {
    !directives(source).any(|(directive, text)| match directive {
        "include" => true,
        "define" | "undef" => {
            matches!(
                name(text),
                "VERTEX"
                    | "PIXEL"
                    | "effect"
                    | "position"
                    | "varying"
                    | "extern"
                    | "uniform"
                    | "return"
                    | "const"
                    | "in"
                    | "out"
                    | "inout"
                    | "if"
                    | "else"
                    | "for"
                    | "while"
            ) || super::sockets::ty(name(text)).is_some()
        }
        _ => false,
    })
}

/// Types of macros that always stand for the same number, such as PI or
/// `(2.0 * 3.14)`.
pub(super) fn constants(source: &str) -> BTreeMap<&str, &'static str> {
    let mut types = BTreeMap::new();
    for (directive, text) in directives(source) {
        if directive != "define" {
            continue;
        }
        let name = name(text);
        let body = text[name.len()..].split("//").next().unwrap_or_default();
        let body = body.split("/*").next().unwrap_or_default().trim();
        let value = body
            .strip_prefix('(')
            .and_then(|v| v.strip_suffix(')'))
            .unwrap_or(body)
            .trim();
        let digits = value.strip_suffix(['f', 'F', 'u', 'U']).unwrap_or(value);
        let ty = digits
            .ends_with(|c: char| c.is_ascii_digit() || c == '.')
            .then(|| digits.parse::<f64>().ok())
            .flatten()
            .and_then(|_| super::wires::scalar(value))
            .or_else(|| arithmetic(body));
        types
            .entry(name)
            .and_modify(|known| {
                if *known != ty {
                    *known = None;
                }
            })
            .or_insert(ty);
    }
    types
        .into_iter()
        .filter_map(|(name, ty)| Some((name, ty?)))
        .collect()
}

/// The type of a parenthesized calculation with numbers only.
fn arithmetic(body: &str) -> Option<&'static str> {
    let inner = body.strip_prefix('(')?.strip_suffix(')')?;
    let mut types = inner
        .split(['+', '-', '*', '/', '(', ')'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            part.trim_end_matches(['f', 'F'])
                .parse::<f64>()
                .ok()
                .and_then(|_| super::wires::scalar(part))
        });
    let first = types.next()??;
    types.try_fold(first, |known, ty| match (known, ty?) {
        ("int", "int") => Some("int"),
        ("int" | "float", "int" | "float") => Some("float"),
        _ => None,
    })
}

/// Macros whose expansion assigns a value, directly or through another macro.
pub(super) fn mutating(source: &str) -> BTreeSet<String> {
    let joined = source.replace("\\\r\n", " ").replace("\\\n", " ");
    let bodies: Vec<(&str, &str)> = directives(&joined)
        .filter(|(directive, _)| *directive == "define")
        .map(|(_, text)| (name(text), &text[name(text).len()..]))
        .collect();
    let assigns = |body: &str| {
        let plain = ["==", "<=", ">=", "!="]
            .iter()
            .fold(body.to_owned(), |text, op| text.replace(op, " "));
        plain.contains('=') || plain.contains("++") || plain.contains("--")
    };
    let mut found = BTreeSet::new();
    loop {
        let before = found.len();
        for (name, body) in &bodies {
            if assigns(body) || words(body).any(|word| found.contains(word)) {
                found.insert((*name).to_owned());
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

pub(super) fn authored_definitions(source: &str) -> BTreeSet<&str> {
    directives(source)
        .filter(|(directive, _)| *directive == "define")
        .map(|(_, text)| name(text))
        .collect()
}

pub(super) fn is_invocation(source: &str, node: Node<'_>, definitions: &BTreeSet<&str>) -> bool {
    let name_node = node.child_by_field_name("function").unwrap_or(node);
    definitions.contains(&source[name_node.byte_range()])
}

const UNVERIFIED: &str =
    "Equivalent preprocessed tokens could not be established for every LÖVE stage and target.";

pub(super) fn inline(
    source: &str,
    bytes: Range<usize>,
    project: Option<&ShaderGraphProject<'_>>,
) -> Result<String, &'static str> {
    let invocation = &source[bytes.clone()];
    if invocation.contains(['\r', '\n']) || invocation.contains("/*") || invocation.contains("//") {
        return Err(
            "This invocation contains line breaks or comments that inlining could disturb.",
        );
    }
    if words(invocation).any(|word| word.starts_with("__") || word.starts_with("GL_")) {
        return Err("The invocation depends on context-sensitive compiler macros.");
    }
    let expand = |authored: &str| match project.filter(|_| has_includes(authored)) {
        Some(project) => project.expand(authored),
        None => Ok(authored.to_owned()),
    };
    let expanded = expand(source)?;
    let definitions = authored_definitions(&expanded);
    verify_environment(&expanded, &definitions)?;

    // Delimit the expansion, then compare the entire unmarked translation
    // unit against the proposed edit. Markers alone are not evidence.
    let start = "tua_shader_graph_inline_start";
    let end = "tua_shader_graph_inline_end";
    if expanded.contains(start) || expanded.contains(end) {
        return Err(UNVERIFIED);
    }
    let mut marked = source.to_owned();
    marked.replace_range(bytes.clone(), &format!("{start} {invocation} {end}"));
    let marked = expand(&marked)?;
    let default_targets = [ShaderTarget::Desktop, ShaderTarget::Gles];
    let targets = project
        .map(|project| project.targets)
        .filter(|targets| !targets.is_empty())
        .unwrap_or(&default_targets);
    let mut candidate = None;
    let mut baselines = Vec::new();
    for &target in targets {
        let baseline_units = shader_compile_units(&expanded, target).map_err(|_| UNVERIFIED)?;
        let marked_units = shader_compile_units(&marked, target).map_err(|_| UNVERIFIED)?;
        if baseline_units.len() != marked_units.len() {
            return Err(UNVERIFIED);
        }
        for (baseline, unit) in baseline_units.iter().zip(marked_units) {
            for gamma in [false, true] {
                for high_precision in [false, true] {
                    let profile = Profile {
                        target,
                        gamma,
                        high_precision,
                    };
                    let active = tokens(&unit.source, profile)?;
                    let first = active.iter().position(|token| token == start);
                    let last = active.iter().position(|token| token == end);
                    match (first, last) {
                        (None, None) => {} // This stage/configuration masks the invocation.
                        (Some(first), Some(last)) => {
                            let expanded = active
                                .get(first + 1..last)
                                .filter(|tokens| !tokens.is_empty())
                                .ok_or(UNVERIFIED)?;
                            let replacement = expanded.join(" ");
                            if replacement == invocation
                                || candidate
                                    .as_ref()
                                    .is_some_and(|prior| prior != &replacement)
                            {
                                return Err(UNVERIFIED);
                            }
                            candidate = Some(replacement);
                        }
                        _ => return Err(UNVERIFIED),
                    }
                    baselines.push((profile, baseline.stage, tokens(&baseline.source, profile)?));
                }
            }
        }
    }
    let candidate = candidate.ok_or(UNVERIFIED)?;
    let mut proposed = source.to_owned();
    proposed.replace_range(bytes, &candidate);
    let proposed = expand(&proposed)?;
    for (profile, stage, baseline) in baselines {
        let patched = shader_compile_units(&proposed, profile.target).map_err(|_| UNVERIFIED)?;
        let unit = patched
            .iter()
            .find(|unit| unit.stage == stage)
            .ok_or(UNVERIFIED)?;
        if tokens(&unit.source, profile)? != baseline {
            return Err(UNVERIFIED);
        }
    }
    Ok(candidate)
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .filter(|word| word.starts_with(|ch: char| ch.is_ascii_alphabetic() || ch == '_'))
}

fn verify_environment(source: &str, definitions: &BTreeSet<&str>) -> Result<(), &'static str> {
    if source.len() > 16 * 1024 || source.contains("\\\n") || source.contains("\\\r") {
        return Err("This shader exceeds the macro proof limits.");
    }
    if source
        .lines()
        .any(|line| line.contains('#') && !line.trim_start().starts_with('#'))
    {
        return Err("The shader contains ambiguous preprocessor directive boundaries.");
    }
    for (directive, body) in directives(source) {
        match directive {
            "pragma" if matches!(body, "language glsl1" | "language glsl3") => {}
            "define" if bounded_definition(body) => {}
            "undef" if definitions.contains(body) => {}
            "include" => {
                return Err(
                    "A shader include could not be resolved in the current project snapshot.",
                )
            }
            "if" | "ifdef" | "ifndef" | "elif" => {
                let known = [
                    "defined",
                    "GL_ES",
                    "VERTEX",
                    "PIXEL",
                    "LOVE_GAMMA_CORRECT",
                    "GL_FRAGMENT_PRECISION_HIGH",
                    "LOVE_MULTI_CANVAS",
                ];
                if !words(body).all(|word| known.contains(&word) || definitions.contains(word)) {
                    return Err("A conditional depends on compiler macros outside the configured LÖVE profiles.");
                }
            }
            "else" | "endif" if body.is_empty() => {}
            _ => return Err(UNVERIFIED),
        }
    }
    Ok(())
}

fn bounded_definition(definition: &str) -> bool {
    let macro_name = name(definition);
    if macro_name.is_empty()
        || macro_name.starts_with("GL_")
        || macro_name.starts_with('_')
        || macro_name.starts_with("LOVE_")
        || matches!(macro_name, "PIXEL" | "VERTEX")
        || !macro_name.as_bytes()[0].is_ascii_alphabetic()
    {
        return false;
    }
    let mut parameters = BTreeSet::new();
    let mut body = &definition[macro_name.len()..];
    if let Some(rest) = body.strip_prefix('(') {
        let Some((args, rest)) = rest.split_once(')') else {
            return false;
        };
        for arg in args.split(',').map(str::trim).filter(|arg| !arg.is_empty()) {
            if arg != name(arg) || !parameters.insert(arg) {
                return false;
            }
        }
        body = rest;
    }
    // Permit arithmetic token replacements and non-repeated substitutions.
    // No identifier chains, paste/stringify, location macros, or re-scanning
    // attacker-controlled definitions with exponential token growth.
    body.len() <= 256
        && body.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || b.is_ascii_whitespace()
                || b"_()+-*.%,<>=!?&|^~:".contains(&b)
                || b == b'/'
        })
        && !body.contains("//")
        && !body.contains("/*")
        && words(body).all(|word| parameters.remove(word))
}

#[derive(Clone, Copy)]
struct Profile {
    target: ShaderTarget,
    gamma: bool,
    high_precision: bool,
}

fn tokens(source: &str, profile: Profile) -> Result<Vec<String>, &'static str> {
    let gles = profile.target == ShaderTarget::Gles;
    let predefined = [
        (gles, "GL_ES"),
        (profile.gamma, "LOVE_GAMMA_CORRECT"),
        (profile.high_precision, "GL_FRAGMENT_PRECISION_HIGH"),
    ];
    let mut state = ProcessorState::builder()
        .es_profile(gles)
        .core_profile(!gles);
    for (active, name) in predefined {
        if active {
            state = state.definition(Define::object(name.into(), DefineObject::one(), true));
        }
    }
    let state = state.finish();
    let mut tokens = Vec::new();
    for event in process(source, state) {
        match event.map_err(|_| UNVERIFIED)? {
            Event::Token {
                token,
                masked: false,
            } => {
                let text = token.text();
                if !text.trim().is_empty() && !text.starts_with("//") && !text.starts_with("/*") {
                    tokens.push(text.to_owned());
                }
                if tokens.len() > 32_768 {
                    return Err(UNVERIFIED);
                }
            }
            Event::Error { masked: false, .. } => return Err(UNVERIFIED),
            Event::Directive {
                directive,
                masked: false,
            } if !directive.errors().is_empty() => {
                return Err(UNVERIFIED);
            }
            _ => {}
        }
    }
    Ok(tokens)
}
