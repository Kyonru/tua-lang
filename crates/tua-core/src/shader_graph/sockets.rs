//! Only annotate expressions whose type, binding and evaluation context are
//! known. The syntax projection remains available for everything else.
use super::{wires, Function, GraphNode};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Clone, Copy, Debug)]
pub struct Socket {
    #[serde(rename = "type")]
    pub ty: &'static str,
    pub owner: usize,
    pub stage: &'static str,
    pub block: usize,
    pub statement: usize,
    pub input: bool,
    pub binding: Option<usize>,
    /// Name token of a single initialized declaration. Its result may be
    /// read later even when moving the call itself would be unsafe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local: Option<usize>,
    /// Stable producer and channel for compact display. A lexical binding
    /// alone does not prove that the value is still the initializer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow: Option<(usize, &'static str)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub love: Option<(&'static str, &'static str)>,
    pub boundary: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operation: Option<&'static str>,
    /// Operand that stays in place when moving this operation to a wire.
    #[serde(rename = "moveInput", skip_serializing_if = "Option::is_none")]
    pub move_input: Option<usize>,
    pub swappable: bool,
}

pub(super) fn ty(s: &str) -> Option<&'static str> {
    match s {
        "number" => return Some("float"),
        "sampler2D" => return Some("Image"),
        _ => {}
    }
    [
        "float", "bool", "vec2", "vec3", "vec4", "mat3", "mat4", "Image", "int", "uint",
    ]
    .into_iter()
    .find(|t| *t == s)
}

pub(super) fn stage(f: &Function) -> &'static str {
    if f.output.as_deref() == Some("vec4") {
        let image = f.input_types.get(1).and_then(|t| ty(t)) == Some("Image");
        if f.name == "effect"
            && matches!(f.input_types.as_slice(), [c, _, uv, at] if c == "vec4" && uv == "vec2" && at == "vec2")
            && image
        {
            return "pixel";
        }
        if f.name == "position" && f.input_types == ["mat4", "vec4"] {
            return "vertex";
        }
    }
    "helper"
}

fn width(t: &str) -> Option<usize> {
    match t {
        "float" => Some(1),
        "vec2" => Some(2),
        "vec3" => Some(3),
        "vec4" => Some(4),
        _ => None,
    }
}

fn call(name: &str, args: &[&'static str]) -> Option<&'static str> {
    let first = *args.first()?;
    let same = args.iter().all(|&t| t == first);
    match (name, args) {
        ("mat3" | "mat4", ["float"]) => ty(name),
        ("float" | "int", ["float" | "int" | "bool"]) => ty(name),
        ("float" | "int", _) => None,
        ("Texel", ["Image", "vec2"] | ["Image", "vec2", "float"]) => Some("vec4"),
        ("vec2" | "vec3" | "vec4", _) => {
            let count: usize = args
                .iter()
                .map(|t| width(t))
                .collect::<Option<Vec<_>>>()?
                .iter()
                .sum();
            (args == ["float"] || count == width(name)?).then(|| ty(name))?
        }
        ("cross", ["vec3", "vec3"]) => Some("vec3"),
        ("length" | "distance" | "dot", _) if same && width(first).is_some() => Some("float"),
        ("mix", [a, b, t]) if a == b && (t == a || *t == "float") && width(a).is_some() => {
            Some(first)
        }
        ("smoothstep", [a, b, x]) if a == b && (*a == "float" || a == x) && width(x).is_some() => {
            Some(*x)
        }
        ("step", ["float", x]) if width(x).is_some() => Some(*x),
        ("clamp", [_, "float", "float"]) | ("min" | "max" | "mod", [_, "float"])
            if width(first).is_some() =>
        {
            Some(first)
        }
        ("Texel" | "cross", _) => None,
        _ if same && width(first).is_some() => Some(first),
        _ => None,
    }
}

fn binary(op: &str, a: &'static str, b: &'static str) -> Option<&'static str> {
    match op {
        "*" if a == "mat3" && b == "vec3" => Some("vec3"),
        "*" if a == "mat4" && b == "vec4" => Some("vec4"),
        "+" | "-" | "*" | "/" if width(a).is_some() && width(b).is_some() => {
            if a == b || b == "float" {
                Some(a)
            } else if a == "float" {
                Some(b)
            } else {
                None
            }
        }
        "==" | "!=" if a == b => Some("bool"),
        "<" | ">" | "<=" | ">=" if a == "float" && b == "float" => Some("bool"),
        _ => None,
    }
}

/// A unary operator is not always projected, so read it from the source.
fn operator<'a>(n: &'a GraphNode, token: &'a str) -> Option<&'a str> {
    match n.kind {
        "unary_expression" => token.get(..1),
        _ => n.operator.as_deref(),
    }
}

/// Whether a macro argument keeps its value beside any operator.
fn atomic(n: &GraphNode) -> bool {
    !matches!(
        n.kind,
        "binary_expression" | "conditional_expression" | "assignment_expression"
    )
}

/// Desktop LÖVE accepts more than the rules above: whole numbers become
/// floats, and both arms of `?:` or a negated value keep their type.
pub(super) fn loose(
    kind: &str,
    operator: Option<&str>,
    name: &str,
    args: &[&'static str],
) -> Option<&'static str> {
    let float = |t: &'static str| if t == "int" { "float" } else { t };
    match (kind, args) {
        ("binary_expression", ["int", "int"]) => match operator? {
            "+" | "-" | "*" | "/" | "%" => Some("int"),
            "<" | ">" | "<=" | ">=" | "==" | "!=" => Some("bool"),
            _ => None,
        },
        ("binary_expression", ["bool", "bool"]) => {
            matches!(operator?, "&&" | "||" | "^^").then_some("bool")
        }
        ("binary_expression", [a, b]) => binary(operator?, float(a), float(b)),
        ("unary_expression", ["bool"]) if operator == Some("!") => Some("bool"),
        ("unary_expression", [value]) if operator == Some("-") => {
            (*value == "int" || width(value).is_some()).then_some(*value)
        }
        ("conditional_expression", ["bool", a, b]) if a == b => Some(*a),
        ("conditional_expression", ["bool", a, b]) if float(a) == float(b) => Some("float"),
        ("function_call", ["int", ..])
            if matches!(name, "abs" | "sign" | "min" | "max" | "clamp")
                && args.iter().all(|t| *t == "int") =>
        {
            Some("int")
        }
        ("function_call", _) => {
            let name = if name == "texture2D" { "Texel" } else { name };
            let args: Vec<_> = args.iter().map(|t| float(t)).collect();
            super::ports::signature(name, args.len())?;
            call(name, &args)
        }
        _ => None,
    }
}

/// The channels that a swizzle such as `uv.xy` reads.
pub(super) fn swizzle(base: &str, field: &str) -> Option<&'static str> {
    let size = width(base)?;
    if size < 2
        || !["xyzw", "rgba", "stpq"]
            .iter()
            .any(|s| field.chars().all(|c| s[..size].contains(c)))
    {
        return None;
    }
    ["float", "vec2", "vec3", "vec4"]
        .get(field.len().checked_sub(1)?)
        .copied()
}

/// What macros stand for. When a directive locks the shader, a value
/// that uses another macro takes the type its declaration or return requires,
/// so one macro does not hide the whole result.
pub(super) struct Macros<'a> {
    pub all: &'a super::expansion::Macros,
    pub locked: bool,
}

// Restrict source links to straight-line statements. A declaration in a
// different branch, a shadow or a conditional side effect needs a source edit.
pub(super) fn annotate(
    nodes: &mut [GraphNode],
    children: &[Vec<usize>],
    owners: &[Option<usize>],
    source: &str,
    varying_types: &BTreeMap<usize, &'static str>,
    macros: &Macros<'_>,
    show: bool,
) {
    let text = |n: &GraphNode| &source[n.bytes.clone()];
    let mut locals = BTreeMap::new();
    for (i, n) in nodes.iter().enumerate() {
        if n.kind != "declarator" {
            continue;
        }
        let Some(owner) = owners[i] else { continue };
        let Some(&name) = children[i].iter().find(|&&c| nodes[c].kind == "identifier") else {
            continue;
        };
        let key = (owner, text(&nodes[name]));
        let local = (|| {
            let (block, statement) = wires::context(nodes, i)?;
            let [t, _, init] = children[i].as_slice() else {
                return None;
            };
            // `float a[3]`: the third part is a length, not a value.
            if text(&nodes[*init]).starts_with('[') {
                return None;
            }
            let ty = ty(text(&nodes[*t]).trim_start_matches("const ").trim())?;
            Some((block, statement, ty, *init))
        })();
        locals.entry(key).and_modify(|v| *v = None).or_insert(local);
    }
    // Values typed only by `loose`, or from one. They show a type and have a
    // preview, but the canvas does not rewire them.
    let mut shown_only = vec![false; nodes.len()];
    for i in (0..nodes.len()).rev() {
        let Some(owner) = owners[i] else { continue };
        let Some(f) = nodes[owner].function.as_ref() else {
            continue;
        };
        let n = &nodes[i];
        let Some(parent) = n.parent else { continue };
        if n.kind == "array_specifier" || text(n).starts_with('[') {
            continue;
        }
        if n.kind == "parameter_declaration" && (f.helper || stage(f) != "helper") {
            if let Some(j) = children[parent].iter().position(|&idx| idx == i) {
                if let Some(p) = f.ports.get(j).filter(|p| p.role != "out") {
                    if !f.helper
                        && (!matches!(p.role.as_str(), "input" | "texture")
                            || locals.contains_key(&(owner, p.name.as_str()))
                            || f.inputs.iter().filter(|name| **name == p.name).count() != 1)
                    {
                        continue;
                    }
                    if let Some(&body) = children[owner].last() {
                        let socket = Socket {
                            ty: ty(&p.ty).unwrap(),
                            owner,
                            stage: stage(f),
                            block: body,
                            statement: n.bytes.start,
                            input: false,
                            binding: None,
                            local: None,
                            flow: None,
                            love: None,
                            boundary: false,
                            operation: None,
                            swappable: false,
                            move_input: None,
                        };
                        nodes[i].parameter_index = Some(j);
                        nodes[i].socket = Some(socket);
                    }
                }
            }
            continue;
        }
        let Some((block, statement)) = wires::context(nodes, i) else {
            continue;
        };
        let token = text(n);
        let mut binding = None;
        let mut love = None;
        let types = |idx: usize| nodes[idx].socket.map(|s| s.ty);
        let args = &children[i];
        let inferred = match n.kind {
            _ if n.numeric || n.kind == "bool_literal" => wires::scalar(token),
            "identifier" if n.macro_invocation => macros.all.value(token),
            "identifier" if nodes[parent].kind != "function_call" => {
                if let Some((call, port)) = n.result_source {
                    binding = Some(call);
                    ty(&nodes[call].results[port].ty)
                } else if let Some(local) = locals.get(&(owner, token)) {
                    local.and_then(|(b, start, t, init)| {
                        if block != b || start >= statement {
                            return None;
                        }
                        binding = Some(init);
                        Some(t)
                    })
                } else if let Some(ty) = varying_types.get(&i) {
                    Some(*ty)
                } else if let Some(decl) = n.uniform_source {
                    binding = Some(decl);
                    nodes[decl].uniform.as_ref().and_then(|u| ty(&u.ty))
                } else {
                    f.inputs
                        .iter()
                        .position(|v| v == token)
                        .and_then(|j| ty(&f.input_types[j]))
                        .or_else(|| {
                            let op = super::catalog::supplied(token, stage(f))?;
                            love = Some((op.id, if op.id == "screenSize" { "raw" } else { "out" }));
                            Some(op.love?.ty)
                        })
                }
            }
            "field_expression" if args.len() == 2 => types(args[0]).and_then(|t| {
                let field = text(&nodes[args[1]]);
                if nodes[args[0]].socket?.love == Some(("screenSize", "raw")) {
                    love = match field {
                        "x" | "r" | "s" => Some(("screenSize", "width")),
                        "y" | "g" | "t" => Some(("screenSize", "height")),
                        "xy" | "rg" | "st" => Some(("screenSize", "size")),
                        _ => None,
                    };
                }
                swizzle(t, field)
            }),
            "parenthesized_expression" if args.len() == 1 => types(args[0]),
            "binary_expression" if args.len() == 2 => types(args[0])
                .zip(types(args[1]))
                .and_then(|(a, b)| binary(n.operator.as_deref()?, a, b)),
            "function_call" if n.callee.is_some() && args.len() == 2 => {
                let def = nodes[n.callee.unwrap()].function.as_ref().unwrap();
                let actual = &children[args[1]];
                (def.helper
                    && n.callee.unwrap() < owner
                    && def.ports.len() == actual.len()
                    && def.ports.iter().zip(actual).all(|(p, &a)| {
                        if p.role == "out" {
                            n.results.iter().any(|r| r.argument == Some(a))
                        } else {
                            types(a) == ty(&p.ty)
                        }
                    }))
                .then(|| def.output.as_deref().and_then(ty))
                .flatten()
            }
            "function_call" if n.parameters.is_some() && args.len() == 2 => children[args[1]]
                .iter()
                .map(|&a| Some((types(a)?, atomic(&nodes[a]))))
                .collect::<Option<Vec<_>>>()
                .and_then(|given| macros.all.call(text(&nodes[args[0]]), &given)),
            "function_call" if n.builtin.is_some() && args.len() == 2 => {
                let name = text(&nodes[args[0]]);
                children[args[1]]
                    .iter()
                    .map(|&c| types(c))
                    .collect::<Option<Vec<_>>>()
                    .and_then(|ts| call(name, &ts))
            }
            _ => None,
        };
        let relaxed = || {
            if !show || n.callee.is_some() || n.macro_invocation {
                return None;
            }
            let name = args.first().map(|&a| text(&nodes[a])).unwrap_or_default();
            let operands = match n.kind {
                "function_call" if args.len() == 2 => &children[args[1]],
                "function_call" => return None,
                _ => args,
            };
            let known = operands
                .iter()
                .map(|&a| types(a))
                .collect::<Option<Vec<_>>>()?;
            loose(n.kind, operator(n, token), name, &known)
        };
        let guessed = inferred.is_none().then(relaxed).flatten();
        let only_shown = guessed.is_some()
            || args.iter().any(|&a| {
                shown_only[a]
                    || nodes[a].kind == "argument_list"
                        && children[a].iter().any(|&b| shown_only[b])
            });
        let inferred = inferred.or(guessed);
        let required = || match (nodes[parent].kind, children[parent].as_slice()) {
            ("return_statement", [value]) if *value == i => f.output.as_deref().and_then(ty),
            ("declarator", [declared, _, value]) if *value == i => {
                ty(text(&nodes[*declared]).trim_start_matches("const ").trim())
            }
            _ => None,
        };
        // Beside macros the required type is the value's own. Elsewhere it
        // only shows what the source already promises.
        let promised = inferred.is_none() && !macros.locked;
        let wanted = (show || macros.locked).then(required).flatten();
        let Some(ty) = inferred.or(wanted) else {
            continue;
        };
        let only_shown = only_shown || promised;
        let parent_kind = nodes[parent].kind;
        let boundary = parent_kind == "return_statement" && stage(f) != "helper" && ty == "vec4";
        shown_only[i] = only_shown;
        let input = !only_shown
            && !n.sealed
            && match parent_kind {
                "assignment_expression" => children[parent].last() == Some(&i),
                "declarator" => children[parent].last() == Some(&i) && children[parent].len() == 3,
                "argument_list" => nodes[parent].parent.is_some_and(|p| {
                    nodes[p].builtin.is_some()
                        || nodes[p].parameters.is_some()
                        || nodes[p].callee.is_some_and(|idx| {
                            let def = nodes[idx].function.as_ref().unwrap();
                            def.helper
                                && idx < owner
                                && children[parent]
                                    .iter()
                                    .position(|&j| j == i)
                                    .and_then(|j| def.ports.get(j))
                                    .is_some_and(|port| {
                                        port.role != "out" && self::ty(&port.ty) == Some(ty)
                                    })
                        })
                }),
                "return_statement" => f.output.as_deref().and_then(self::ty) == Some(ty),
                "binary_expression" | "parenthesized_expression" => true,
                _ => false,
            }
            && (n.callee.is_none() || !n.results.is_empty() || super::recipes::pure_call(nodes, n))
            && !token.contains("/*")
            && !token.contains("//")
            && !source[statement..].starts_with("const ");
        if f.helper && n.kind == "identifier" && binding.is_none() {
            nodes[i].parameter_index = f.inputs.iter().position(|arg| arg == token);
        }
        nodes[i].socket = Some(Socket {
            ty,
            owner,
            stage: stage(f),
            block,
            statement,
            input,
            binding,
            local: match children[parent].as_slice() {
                [decl, name, init]
                    if !only_shown
                        && parent_kind == "declarator"
                        && *init == i
                        && nodes[*name].kind == "identifier"
                        && self::ty(text(&nodes[*decl])) == Some(ty)
                        && nodes[i]
                            .parent
                            .and_then(|p| nodes[p].parent)
                            .is_some_and(|list| children[list].len() == 1) =>
                {
                    Some(*name)
                }
                _ => None,
            },
            flow: None,
            love,
            boundary,
            operation: None,
            swappable: false,
            move_input: input
                .then(|| movable_operand(nodes, children, i, source, ty))
                .flatten(),
        });
    }
    // Result names supply types during inference. Only now can we tell
    // which occurrences actually read the original helper output.
    if nodes.iter().any(|n| !n.results.is_empty()) {
        retain_result_reads(nodes, owners, source);
    }
    stable_sources(nodes, children, owners, source);
    for i in 0..nodes.len() {
        let node = &nodes[i];
        if node.builtin.is_none() && node.kind != "binary_expression" {
            continue;
        }
        if let Ok((op, args)) = super::fragment::catalog_expression(nodes, children, i, source) {
            if args
                .iter()
                .zip(&op.inputs)
                .all(|(&arg, port)| nodes[arg].socket.is_some_and(|s| s.ty == port.ty))
            {
                let swappable = op.swappable
                    && args
                        .iter()
                        .all(|&arg| super::rewire::pure_operand(nodes, children, arg));
                let socket = nodes[i].socket.as_mut().unwrap();
                socket.operation = Some(op.id);
                socket.swappable = swappable;
            }
        }
    }
}

// A socket inside (v).x may look like an input even when the whole
// expression is an assignment target, increment or out argument.
pub(super) fn proven_read<'a>(nodes: &'a [GraphNode], mut node: &'a GraphNode) -> bool {
    while let Some(parent) = node
        .parent
        .map(|i| &nodes[i])
        .filter(|p| matches!(p.kind, "parenthesized_expression" | "field_expression"))
    {
        node = parent;
    }
    node.socket.is_some_and(|s| s.input)
}

fn retain_result_reads(nodes: &mut [GraphNode], owners: &[Option<usize>], source: &str) {
    // Track possible writes in source order, including ones in nested blocks.
    // A later write must not erase earlier edges or other outputs of the call.
    let mut last_write = BTreeMap::new();
    for (i, owner) in owners.iter().enumerate() {
        let n = &nodes[i];
        if n.kind != "identifier" {
            continue;
        }
        let key = (owner, &source[n.bytes.clone()]);
        if !proven_read(nodes, n) {
            last_write.insert(key, n.bytes.start);
        }
        if let Some((call, _)) = n.result_source {
            if last_write
                .get(&key)
                .is_some_and(|&at| at >= nodes[call].bytes.end)
            {
                nodes[i].result_source = None;
            }
        }
    }
}

// Only move the operator itself and literal settings. Other expressions
// must stay at their evaluation site, even if the types happen to agree.
fn movable_operand(
    nodes: &[GraphNode],
    children: &[Vec<usize>],
    i: usize,
    source: &str,
    ty: &str,
) -> Option<usize> {
    let node = &nodes[i];
    let (args, last) = match (node.kind, children[i].as_slice()) {
        ("function_call", [name, list]) => {
            let name = &source[nodes[*name].bytes.clone()];
            let helper = node
                .callee
                .and_then(|idx| nodes[idx].function.as_ref())
                .is_some_and(|f| f.wire_type() == Some(ty));
            if !helper
                && !node
                    .builtin
                    .as_ref()
                    .is_some_and(|b| b.scalar_math || name == "normalize")
            {
                return None;
            }
            (&children[*list], matches!(name, "step" | "smoothstep"))
        }
        ("binary_expression", [_, _])
            if matches!(node.operator.as_deref(), Some("+" | "-" | "*" | "/")) =>
        {
            (&children[i], false)
        }
        _ => return None,
    };
    let matches = |i: usize| nodes[i].socket.is_some_and(|s| s.input && s.ty == ty);
    let primary = if last {
        *args.last()?
    } else {
        *args
            .iter()
            .find(|&&i| matches(i) && !nodes[i].numeric)
            .or_else(|| args.iter().find(|&&i| matches(i)))?
    };
    (matches(primary) && args.iter().all(|&i| i == primary || nodes[i].numeric)).then_some(primary)
}

// Only bypass a name when every use in its function is a proven read.
// In particular, a component write, an out argument or a nested shadow
// must not turn a saved coordinate into a wire from a different value.
fn stable_sources(
    nodes: &mut [GraphNode],
    children: &[Vec<usize>],
    owners: &[Option<usize>],
    source: &str,
) {
    let mut parameters = BTreeMap::new();
    let mut blocked = BTreeSet::new();
    let mut links = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        let Some(owner) = owners[i] else { continue };
        if node.kind == "parameter_declaration" && node.socket.is_some_and(|s| s.stage != "helper")
        {
            if let Some(&name) = children[i].last() {
                parameters.insert((owner, &source[nodes[name].bytes.clone()]), i);
            }
            continue;
        }
        if node.kind != "identifier" {
            continue;
        }
        let Some(parent) = node.parent else { continue };
        if nodes[parent].kind == "parameter_declaration"
            || (nodes[parent].kind == "declarator" && children[parent].get(1) == Some(&i))
        {
            continue;
        }
        let key = (owner, &source[node.bytes.clone()]);
        let parameter = parameters.get(&key).copied();
        let mut value = i;
        let mut channel = "out";
        if nodes[parent].kind == "field_expression" {
            value = parent;
            channel = match children[parent].as_slice() {
                [base, field] if *base == i && node.socket.is_some_and(|s| s.ty == "vec4") => {
                    match &source[nodes[*field].bytes.clone()] {
                        "x" | "r" | "s" => "r",
                        "y" | "g" | "t" => "g",
                        "z" | "b" | "p" => "b",
                        "w" | "a" | "q" => "a",
                        "rgb" | "xyz" | "stp" => "rgb",
                        _ => "",
                    }
                }
                [base, field] if *base == i => match &source[nodes[*field].bytes.clone()] {
                    "x" | "r" | "s" => "x",
                    "y" | "g" | "t" => "y",
                    "z" | "b" | "p" => "z",
                    _ => "",
                },
                _ => "",
            };
        }
        let Some(input) = nodes[value]
            .socket
            .filter(|s| s.input && proven_read(nodes, &nodes[value]))
        else {
            blocked.insert(key);
            continue;
        };
        // Keep a multi-component read as authored GLSL. It has no single
        // channel handle, but a proven read does not invalidate other uses.
        if channel.is_empty() {
            continue;
        }
        let Some(producer) = parameter.or_else(|| node.socket?.binding) else {
            continue;
        };
        // Helper ports have their own per-output, statement-sensitive edges.
        if !nodes[producer].results.is_empty()
            && (channel == "out"
                || nodes[producer].results.len() != 1
                || node.result_source != Some((producer, 0)))
        {
            continue;
        }
        if let Some(s) = nodes[producer].socket {
            if s.block == input.block
                && s.statement < input.statement
                && node.socket.is_some_and(|read| read.ty == s.ty)
            {
                links.push((key, value, producer, channel));
            } else {
                blocked.insert(key);
            }
        }
    }
    for (key, i) in parameters {
        if blocked.contains(&key) {
            nodes[i].socket = None;
            nodes[i].parameter_index = None;
        }
    }
    for (key, value, producer, channel) in links {
        if blocked.contains(&key) {
            continue;
        }
        if let Some(p) = nodes[value]
            .parent
            .filter(|&p| nodes[p].kind == "declarator")
        {
            let [_, name, init] = children[p].as_slice() else {
                continue;
            };
            if *init != value || blocked.contains(&(key.0, &source[nodes[*name].bytes.clone()])) {
                continue;
            }
        }
        nodes[value].socket.as_mut().unwrap().flow = Some((producer, channel));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vector_reads_follow_the_initializer_only_while_unchanged() {
        for gap in [
            "",
            "p.x = 1.0;",
            "p += uv;",
            "{ vec2 p = uv; }",
            "unknown(p);",
        ] {
            let src = format!("vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc) {{ vec2 p = (uv - vec2(0.5, 0.39)); {gap} return vec4(p.x, p.y, length(p), 1.0); }}");
            let graph = super::super::shader_graph(&src, None).unwrap();
            for (read, channel) in [("p.x", "x"), ("p.y", "y"), ("p", "out")] {
                let n = graph
                    .nodes
                    .iter()
                    .rfind(|n| &src[n.bytes.clone()] == read)
                    .unwrap();
                let flow = n.socket.and_then(|s| s.flow);
                if gap.is_empty() {
                    let (index, port) = flow.unwrap();
                    assert_eq!(
                        &src[graph.nodes[index].bytes.clone()],
                        "(uv - vec2(0.5, 0.39))"
                    );
                    assert_eq!(port, channel);
                } else {
                    assert_eq!(flow, None, "{gap}");
                }
            }
        }
    }

    #[test]
    fn stage_and_overload_types_are_source_derived() {
        let source="vec4 effect(vec4 c, Image t, vec2 uv, vec2 sc){vec2 q = uv; return Texel(t,q) * c;} vec4 position(mat4 m,vec4 p){return m * p;}";
        let graph = super::super::shader_graph(source, None).unwrap();
        let get = |s: &str| {
            graph
                .nodes
                .iter()
                .find(|n| &source[n.bytes.clone()] == s && n.socket.is_some())
                .unwrap()
                .socket
                .unwrap()
        };
        assert_eq!(get("q").ty, "vec2");
        assert_eq!(get("t").ty, "Image");
        assert_eq!(get("Texel(t,q)").ty, "vec4");
        assert_eq!(get("Texel(t,q) * c").stage, "pixel");
        assert!(get("m * p").boundary);
        assert_eq!(get("m * p").stage, "vertex");
        assert_eq!(get("m").ty, "mat4");
        assert_eq!(call("mix", &["vec4", "vec3", "float"]), None);
        assert_eq!(binary("<", "float", "float"), Some("bool"));
        assert_eq!(binary("*", "bool", "float"), None);
    }
}
