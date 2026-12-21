//! Palette nodes are expressions in the current document. A reusable subgraph
//! is a top-level GLSL function, with its argument and return as the boundary.
use super::{expansion::Macros, wires, GraphNode, ShaderGraph, ShaderPatch};
use std::collections::{BTreeMap, BTreeSet};

pub struct Function {
    pub name: String,
    pub ports: Vec<super::Parameter>,
    pub helper: bool,
    pub operation: Option<&'static str>,
    pub parameter: Option<String>,
    pub inputs: Vec<String>,
    pub input_types: Vec<String>,
    pub output: Option<String>,
    pub reusable: bool,
    /// Functions that cannot call this one, because it belongs to a stage.
    pub outside: BTreeSet<usize>,
}

#[derive(Clone, Copy)]
pub struct Operand {
    pub function: usize,
    pub input: usize,
    captured: bool,
}

fn function(signature: &str, name: &str) -> Function {
    // Legacy one-float palette wrapping stays deliberately narrow.
    let words: Vec<_> = signature
        .split(|c: char| c.is_whitespace() || matches!(c, '(' | ')'))
        .filter(|part| !part.is_empty())
        .collect();
    let parameter = match words.as_slice() {
        ["float", symbol, "float", arg]
            if *symbol == name && arg.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') =>
        {
            Some((*arg).to_owned())
        }
        _ => None,
    };
    // Never use presentation hints to
    // authorize extraction, wiring or a call to an overloaded function.
    let plain =
        |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_');
    let ports = signature.split_once('(').and_then(|(head, tail)| {
        let mut head = head.split_whitespace();
        let output = head.next()?;
        if !plain(output) || head.next()? != name || head.next().is_some() {
            return None;
        }
        let inputs = tail
            .trim_end()
            .strip_suffix(')')?
            .split(',')
            .filter(|arg| !arg.trim().is_empty() || tail.contains(','))
            .map(|arg| {
                // LÖVE calls these two, whatever precision they ask for.
                // Helpers keep theirs out of reach of signature edits.
                if matches!(name, "effect" | "position") {
                    let words = arg.split_whitespace();
                    let plain = words.filter(|w| !matches!(*w, "highp" | "mediump" | "lowp"));
                    return super::Parameter::parse(&plain.collect::<Vec<_>>().join(" "));
                }
                super::Parameter::parse(arg)
            })
            .collect::<Option<Vec<_>>>()?;
        Some((inputs, Some(output.to_owned())))
    });
    let (ports, output) = ports.unwrap_or_default();
    let inputs = ports.iter().map(|p| p.name.clone()).collect();
    let input_types = ports.iter().map(|p| p.ty.clone()).collect();
    Function {
        ports,
        helper: false,
        operation: None,
        inputs,
        input_types,
        output,
        name: name.to_owned(),
        reusable: false,
        outside: BTreeSet::new(),
        parameter,
    }
}

/// Link each use of a value macro to its only definition, and name the inputs
/// of each function macro.
fn link_macros(
    nodes: &mut [GraphNode],
    children: &[Vec<usize>],
    source: &str,
    macros: &Macros,
    functions: &BTreeSet<&str>,
) {
    if macros.is_empty() {
        return;
    }
    let mut definitions = BTreeMap::new();
    for n in nodes.iter().filter(|n| n.kind == "identifier") {
        let Some(define) = n.parent.filter(|&p| nodes[p].kind.starts_with("preproc_")) else {
            continue;
        };
        if matches!(nodes[define].kind, "preproc_def" | "preproc_function_def") {
            definitions
                .entry(&source[n.bytes.clone()])
                .and_modify(|only| *only = None)
                .or_insert(Some(define));
        }
    }
    let clear = |name: &&str| {
        macros.problem(name, functions, functions).is_none() && !macros.opaque(name, functions)
    };
    let pure: BTreeSet<_> = macros.names().filter(clear).collect();
    definitions.retain(|name, define| define.is_some() && pure.contains(name));
    let known = macros.values();
    for (name, define) in &definitions {
        if let Some(define) = *define {
            nodes[define].macro_type = known.get(name).copied();
            nodes[define].parameters = macros.parameters(name).map(<[_]>::to_vec);
        }
    }
    for i in 0..nodes.len() {
        if !nodes[i].macro_invocation {
            continue;
        }
        let name = super::macros::name(&source[nodes[i].bytes.clone()]);
        nodes[i].pure_macro = pure.contains(name);
        let Some(&define) = definitions.get(name) else {
            continue;
        };
        if nodes[i].kind == "identifier" {
            nodes[i].constant = define.filter(|_| known.contains_key(name));
            continue;
        }
        let Some(parameters) = macros.parameters(name) else {
            continue;
        };
        let &[_, list] = children[i].as_slice() else {
            continue;
        };
        let given = children[list].clone();
        if parameters.len() != given.len() {
            continue;
        }
        nodes[i].parameters = Some(parameters.to_vec());
        // An expression that the macro repeats, skips or takes apart cannot
        // be connected.
        for (port, argument) in given.into_iter().enumerate() {
            if macros.connects(name, port) {
                continue;
            }
            let range = nodes[argument].bytes.clone();
            let inside = nodes.iter_mut().skip(argument);
            for n in inside.take_while(|n| range.contains(&n.bytes.start)) {
                n.sealed = true;
                n.expression_input = false;
            }
        }
    }
}

pub(super) fn annotate(graph: &mut ShaderGraph, source: &str, readable: bool, show: bool) {
    let varying_types = super::varyings::read_types(source, graph);
    let nodes = &mut graph.nodes;
    let mut children = vec![Vec::new(); nodes.len()];
    let mut owners = vec![None; nodes.len()];
    let mut definitions = BTreeMap::new();
    let text = |n: &GraphNode| &source[n.bytes.clone()];
    for (i, node) in nodes.iter().enumerate() {
        if let Some(parent) = node.parent {
            owners[i] = owners[parent];
            if node.kind != "comment" {
                children[parent].push(i);
            }
        }
        if node.kind == "function_definition"
            && node.parent.is_none_or(|p| graph.stages.contains(&p))
        {
            owners[i] = Some(i);
        }
    }
    // Beside the authored text, with precision words blanked out.
    let plain = plain_types(source, &super::directives::uncommented(source));
    for i in 0..nodes.len() {
        if nodes[i].kind != "function_definition" {
            continue;
        }
        let Some(&sig) = children[i]
            .first()
            .filter(|&&s| nodes[s].kind == "function_declarator")
        else {
            continue;
        };
        let Some(&name) = children[sig]
            .iter()
            .find(|&&j| nodes[j].kind == "identifier")
        else {
            continue;
        };
        let symbol = text(&nodes[name]);
        // Inside a conditional block this function may not exist.
        if owners[i] != Some(i) {
            definitions.insert(symbol, None);
            continue;
        }
        let signature = if matches!(symbol, "effect" | "position") {
            &plain[nodes[sig].bytes.clone()]
        } else {
            text(&nodes[sig])
        };
        nodes[i].function = Some(function(signature, symbol));
        definitions
            .entry(symbol)
            .and_modify(|v| *v = None)
            .or_insert(Some(i));
    }
    let safe = !graph.incomplete && !graph.truncated && readable;
    let code = super::directives::uncommented(source);
    super::ports::uniforms(nodes, &owners, &plain, &graph.stages, safe);
    let functions = definitions.keys().copied().collect();
    let macros = Macros::read(&code).with(shared(nodes));
    link_macros(nodes, &children, source, &macros, &functions);
    for i in 0..nodes.len() {
        if nodes[i].function.is_some() {
            let outside = wires::outside(nodes, &owners, source, i);
            nodes[i].function.as_mut().unwrap().outside = outside;
        }
        if let Some(def) = &mut nodes[i].function {
            def.helper = safe
                && definitions[def.name.as_str()] == Some(i)
                && !matches!(def.name.as_str(), "effect" | "position" | "main")
                && def
                    .output
                    .as_deref()
                    .is_some_and(super::subgraph::value_type)
                && def.ports.iter().all(|p| p.valid());
            def.reusable = safe
                && graph.lock.is_none()
                && def.parameter.is_some()
                && definitions[def.name.as_str()] == Some(i);
        }
        if nodes[i].kind == "function_call" && !nodes[i].macro_invocation {
            if let Some(&callee) = children[i].first() {
                let name = text(&nodes[callee]);
                nodes[i].callee = definitions.get(name).copied().flatten();
                if !definitions.contains_key(name) && children[i].len() == 2 {
                    let args = children[i][1];
                    if nodes[args].kind == "argument_list" {
                        nodes[i].builtin = super::ports::signature(name, children[args].len());
                    }
                }
            }
        }
    }
    if !safe {
        return;
    }
    super::recipes::identify(nodes, source);
    wires::annotate(nodes, &children, source);
    super::subgraph::results(nodes, &children, &owners, source);
    super::sockets::annotate(
        nodes,
        &children,
        &owners,
        &plain,
        &varying_types,
        &super::sockets::Macros {
            all: &macros,
            locked: graph.lock.is_some(),
        },
        show,
    );
    // Bottom-up, accept only proven scalar subtrees with at most one free
    // input. Moving a subtree must never capture a local or duplicate a call.
    for i in (0..nodes.len()).rev() {
        let Some(owner) = owners[i] else { continue };
        let Some(def) = &nodes[owner].function else {
            continue;
        };
        let n = &nodes[i];
        let args = &children[i];
        let mut input = Operand {
            function: owner,
            input: i,
            captured: false,
        };
        let operands = match n.kind {
            _ if n.numeric && wires::scalar(text(n)) == Some("float") => &[][..],
            "identifier"
                if n.uniform_source.is_some_and(|decl| {
                    nodes[decl].uniform.as_ref().is_some_and(|u| u.connectable)
                }) || (def.parameter.as_deref() == Some(text(n)) && simple_return(nodes, i))
                    || n.wire
                        .as_ref()
                        .is_some_and(|w| w.binding.is_some() && w.scalar == "float") =>
            {
                input.captured = true;
                &[][..]
            }
            "binary_expression"
                if matches!(n.operator.as_deref(), Some("+" | "-" | "*" | "/"))
                    && args.len() == 2 =>
            {
                args.as_slice()
            }
            "parenthesized_expression" if args.len() == 1 => args.as_slice(),
            "function_call" if n.builtin.as_ref().is_some_and(|b| b.scalar_math) => {
                children[args[1]].as_slice()
            }
            _ => continue,
        };
        if n.kind == "function_call" && operands.is_empty() {
            continue;
        }
        let mut valid = true;
        for (j, &arg) in operands.iter().enumerate() {
            let Some(part) = nodes[arg].operand else {
                valid = false;
                break;
            };
            if input.captured && part.captured {
                valid = false;
                break;
            }
            if j == 0 || part.captured {
                input = part;
            }
        }
        if valid && expression_position(nodes, i) {
            nodes[i].operand = Some(input);
        }
    }
}

/// The source with `highp` and macros such as `PRECISION` left out, so a type
/// reads the same with and without them. Byte offsets are unchanged.
fn plain_types(source: &str, code: &str) -> String {
    let known = super::macros::qualifiers(code);
    super::macros::replace_words(source, |word| {
        let precision = matches!(word, "highp" | "mediump" | "lowp");
        (precision || known.contains_key(word)).then_some("")
    })
}

/// Uniforms that every stage declares once, with their types.
fn shared(nodes: &[GraphNode]) -> BTreeMap<String, &'static str> {
    let mut found = BTreeMap::new();
    for uniform in nodes.iter().filter_map(|n| n.uniform.as_ref()) {
        // A local with the same name can have another type.
        let hidden = uniform.shadowed != uniform.outside;
        found
            .entry(uniform.name.clone())
            .and_modify(|ty| *ty = None)
            .or_insert(super::sockets::ty(&uniform.ty).filter(|_| !hidden));
    }
    let typed = |(name, ty): (_, Option<_>)| Some((name, ty?));
    found.into_iter().filter_map(typed).collect()
}

fn simple_return(nodes: &[GraphNode], mut i: usize) -> bool {
    while let Some(parent) = nodes[i].parent {
        if nodes[parent].kind == "return_statement" {
            return nodes[parent]
                .parent
                .and_then(|p| nodes[p].parent)
                .and_then(|p| nodes[p].parent)
                .is_some_and(|p| nodes[p].kind == "function_definition");
        }
        i = parent;
    }
    false
}

fn expression_position(nodes: &[GraphNode], mut i: usize) -> bool {
    while let Some(parent) = nodes[i].parent {
        match nodes[parent].kind {
            "return_statement" | "expression_statement" => return true,
            "assignment_expression" if nodes[i].bytes.start > nodes[parent].bytes.start => (),
            "function_call" if nodes[i].kind == "argument_list" => (),
            "argument_list"
            | "binary_expression"
            | "parenthesized_expression"
            | "conditional_expression" => (),
            _ => return false,
        }
        i = parent;
    }
    false
}

pub(super) fn connect_draft(
    source: &str,
    graph: &ShaderGraph,
    node: &GraphNode,
    operation: &str,
    value: &str,
) -> Result<ShaderPatch, &'static str> {
    if graph.incomplete
        || graph.truncated
        || !node.numeric
        || !node.expression_input
        || node.operand.is_none()
        || !node
            .wire
            .as_ref()
            .is_some_and(|w| w.scalar == "float" && w.name.is_none())
    {
        return Err("Connect to a float literal in a complete shader.");
    }
    if value.len() > 128
        || wires::scalar(value) != Some("float")
        || !value.parse::<f32>().is_ok_and(f32::is_finite)
    {
        return Err("Enter a finite float such as 0.5.");
    }
    let literal = super::verify_number(source, node, value)?;
    let expression = match operation {
        "float" => literal,
        "sin" | "cos" => {
            if graph.nodes.iter().any(|n| {
                n.kind == "identifier"
                    && &source[n.bytes.clone()] == operation
                    && n.parent
                        .is_none_or(|p| graph.nodes[p].kind != "function_call")
            }) {
                return Err("The shader declares a conflicting name.");
            }
            format!("{operation}({value})")
        }
        _ => return Err("Unknown draft operation."),
    };
    wires::checked_patch(source, node.bytes.clone(), expression)
}

pub(super) fn insert(
    source: &str,
    graph: &ShaderGraph,
    node: &GraphNode,
    item: &str,
) -> Result<ShaderPatch, &'static str> {
    if item == "constant" {
        return wires::promote(source, node, None);
    }
    let operand = node
        .operand
        .ok_or("Choose a float input or a supported float expression.")?;
    let old = &source[node.bytes.clone()];
    let new_text = match item {
        "add" => format!("({old} + 0.0)"),
        "subtract" => format!("({old} - 0.0)"),
        "multiply" => format!("({old} * 1.0)"),
        "divide" => format!("({old} / 1.0)"),
        "min" | "max" | "pow" | "mod" => format!("{item}({old}, 1.0)"),
        "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "radians" | "degrees" | "abs"
        | "fract" | "floor" | "ceil" | "sqrt" => format!("{item}({old})"),
        "clamp" => format!("clamp({old}, 0.0, 1.0)"),
        "mix" => format!("mix({old}, 1.0, 0.5)"),
        "step" => format!("step(0.5, {old})"),
        "negate" => format!("(-({old}))"),
        "oneMinus" => format!("(1.0 - {old})"),
        "smoothstep" => format!("smoothstep(0.0, 1.0, {old})"),
        _ => {
            let symbol = item.strip_prefix("call:").ok_or("Unknown palette item.")?;
            let available = graph.nodes[..operand.function].iter().any(|n| {
                n.function
                    .as_ref()
                    .is_some_and(|f| f.reusable && f.name == symbol)
            });
            if !available
                || graph.nodes[operand.function..].iter().any(|n| {
                    n.bytes.start < node.bytes.start
                        && n.kind == "identifier"
                        && &source[n.bytes.clone()] == symbol
                        && n.parent
                            .is_some_and(|p| graph.nodes[p].kind != "function_call")
                })
            {
                return Err("Choose an earlier, unshadowed float subgraph.");
            }
            format!("{symbol}({old})")
        }
    };
    wires::checked_patch(source, node.bytes.clone(), new_text)
}

/// Wrap one texture sample in a plain helper. Keep the original argument
/// tokens (including comments) and evaluate each argument exactly once.
pub(super) fn sample(
    source: &str,
    graph: &ShaderGraph,
    node: &GraphNode,
    helper: &str,
    arguments: &str,
) -> Result<ShaderPatch, &'static str> {
    if graph.incomplete
        || graph.truncated
        || graph.lock.is_some()
        || !node
            .builtin
            .as_ref()
            .is_some_and(|b| b.title == "Texel" && b.inputs.len() == 2)
    {
        return Err(
            "Select a two-input Texel in a complete shader without conditional directives.",
        );
    }
    let (owner, function) = graph
        .nodes
        .iter()
        .enumerate()
        .find(|(_, n)| {
            n.function.is_some()
                && n.bytes.start < node.bytes.start
                && n.bytes.end >= node.bytes.end
        })
        .ok_or("Choose a Texel inside a function.")?;
    let definition = super::shader_graph(helper, None)?;
    let Some(def) = definition.nodes.first().and_then(|n| n.function.as_ref()) else {
        return Err("Invalid preset helper.");
    };
    let extras: Vec<_> = arguments.split_whitespace().collect();
    if definition.incomplete
        || definition.truncated
        || definition.nodes[0].bytes != (0..helper.len())
        || !def.name.starts_with("tua")
        || def.output.as_deref() != Some("vec4")
        || def.inputs.len() != extras.len() + 2
        || !helper.starts_with(&format!("vec4 {}(Image tex, vec2 uv", def.name))
        || extras.iter().enumerate().any(|(i, arg)| {
            if i == 0 && *arg == "time" {
                return false;
            }
            wires::scalar(arg) != Some("float") || !arg.parse::<f32>().is_ok_and(f32::is_finite)
        })
    {
        return Err("Invalid texture preset signature.");
    }
    let nl = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let name = &def.name;
    let mut prefix = String::new();
    let contains = |symbol: &str| {
        graph
            .nodes
            .iter()
            .any(|n| n.kind == "identifier" && &source[n.bytes.clone()] == symbol)
    };
    if extras.first() == Some(&"time") {
        if !contains("time") {
            prefix.push_str(&format!("extern number time;{nl}{nl}"));
        } else if !graph.nodes[..owner].iter().any(|n| {
            n.uniform
                .as_ref()
                .is_some_and(|u| u.name == "time" && u.connectable && !u.shadowed.contains(&owner))
        }) {
            return Err(
                "This preset needs an unshadowed float time uniform above the selected function.",
            );
        }
    }
    let code = helper.replace('\n', nl);
    if contains(name) {
        let existing = graph.nodes[..owner]
            .iter()
            .any(|n| n.function.is_some() && source[n.bytes.clone()] == code);
        let shadowed = graph.nodes[owner..].iter().any(|n| {
            n.bytes.start < node.bytes.start
                && n.kind == "identifier"
                && &source[n.bytes.clone()] == name
                && n.parent
                    .is_some_and(|p| graph.nodes[p].kind != "function_call")
        });
        if !existing || shadowed {
            return Err("A different definition already uses this preset name.");
        }
    } else {
        prefix.push_str(&format!("{code}{nl}{nl}"));
    }
    let start = if prefix.is_empty() {
        node.bytes.start
    } else {
        function.bytes.start
    };
    let keep = &source[start..node.bytes.start];
    let original = source[node.bytes.clone()]
        .strip_prefix("Texel")
        .and_then(|s| s.strip_suffix(')'))
        .ok_or("Expected a complete texture sample.")?;
    let suffix = if extras.is_empty() {
        String::new()
    } else {
        format!(", {}", extras.join(", "))
    };
    wires::checked_patch(
        source,
        start..node.bytes.end,
        format!("{prefix}{keep}{name}{original}{suffix})"),
    )
}

pub(super) fn extract(
    source: &str,
    graph: &ShaderGraph,
    node: &GraphNode,
    name: &str,
) -> Result<ShaderPatch, &'static str> {
    let operand = node
        .operand
        .ok_or("Select a float expression with at most one captured input.")?;
    if !name.starts_with("tua")
        || name.len() > 64
        || !name.bytes().all(|b| b.is_ascii_alphanumeric())
        || source
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|s| s == name)
    {
        return Err("Use a unique name starting with tua and containing only letters and digits.");
    }
    let start = graph.nodes[operand.function].bytes.start;
    let arg = graph.nodes[operand.input].bytes.clone();
    let before = &source[node.bytes.start..arg.start];
    let after = &source[arg.end..node.bytes.end];
    let value = &source[arg.clone()];
    let keep = &source[start..node.bytes.start];
    let nl = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let signature = format!("float {name}(");
    let parameter = "float value";
    let header = format!("{signature}{parameter}){nl}{{{nl}    return ");
    let text = format!("{header}{before}value{after};{nl}}}{nl}{nl}{keep}{name}({value})");
    let mut patch = wires::checked_patch(source, start..node.bytes.end, text)?;
    // The captured leaf becomes the helper input. Surrounding expressions
    // span the substitution, whose length can differ from the old spelling.
    let offset = |pos: usize| {
        let relative = pos - node.bytes.start;
        header.len()
            + if pos >= arg.end {
                relative - arg.len() + "value".len()
            } else {
                relative
            }
    };
    // A one-argument list can have the same range as its only child.
    // Start at the selected node and distinguish the input by identity.
    for n in graph
        .nodes
        .iter()
        .skip_while(|n| n.id != node.id)
        .take_while(|n| n.bytes.start < node.bytes.end)
    {
        let (kind, range) = if n.id == graph.nodes[operand.input].id {
            (
                "parameter_declaration",
                signature.len()..signature.len() + parameter.len(),
            )
        } else {
            (n.kind, offset(n.bytes.start)..offset(n.bytes.end))
        };
        patch.extracted_ranges.push((n.id.clone(), kind, range));
    }
    Ok(patch)
}

#[cfg(test)]
mod tests {
    use super::super::{shader_graph, shader_graph_edit, GraphAction};

    fn edit(source: &str, text: &str, action: GraphAction<'_>) -> Result<String, String> {
        let graph = shader_graph(source, None)?;
        let node = graph
            .nodes
            .iter()
            .find(|n| &source[n.bytes.clone()] == text)
            .unwrap();
        let patch = shader_graph_edit(source, &node.id, action, None)?;
        let mut next = source.to_owned();
        next.replace_range(patch.bytes, &patch.new_text);
        Ok(next)
    }

    #[test]
    fn wrap_a_texture_sample_once_preserving_scope_and_argument_trivia() {
        let helper =
            "vec4 tuaWave(Image tex, vec2 uv, float t, float a) { return Texel(tex, uv + t * a); }";
        let action = || GraphAction::Sample {
            helper,
            arguments: "time 0.25",
        };
        let sample = "Texel(tex, /*here*/ uv)";
        let source = format!(
            "// keep\r\nvec4 f(Image tex, vec2 uv) {{ return {sample} + Texel(tex, uv); }}\r\n"
        );
        let next = edit(&source, sample, action()).unwrap();
        assert_eq!(next, format!("// keep\r\nextern number time;\r\n\r\n{helper}\r\n\r\nvec4 f(Image tex, vec2 uv) {{ return tuaWave(tex, /*here*/ uv, time, 0.25) + Texel(tex, uv); }}\r\n"));
        let again = edit(&next, "Texel(tex, uv)", action()).unwrap();
        assert_eq!(again.matches("vec4 tuaWave(").count(), 1);
        assert_eq!(again.matches("extern number time;").count(), 1);
        for prefix in ["#line 7\n", "float time;\n", "float tuaWave;\n"] {
            assert!(edit(&format!("{prefix}{source}"), sample, action()).is_err());
        }
        assert!(edit(
            &source.replace("vec2 uv)", "vec2 uv, float time)"),
            sample,
            action()
        )
        .is_err());
    }

    #[test]
    fn extraction_maps_the_input_and_adjusts_enclosing_and_following_nodes() {
        let source = "float f(float angleLong) { return sin(angleLong) * 0.5; }";
        let graph = shader_graph(source, None).unwrap();
        let node = graph
            .nodes
            .iter()
            .find(|n| n.kind == "binary_expression")
            .unwrap();
        let patch =
            shader_graph_edit(source, &node.id, GraphAction::Extract("tuaGain"), None).unwrap();
        let mapped = |old: &str| {
            let (_, _, range) = patch
                .extracted_ranges
                .iter()
                .find(|(id, _, _)| {
                    graph.nodes.iter().any(|n| {
                        n.id == *id && n.kind != "argument_list" && &source[n.bytes.clone()] == old
                    })
                })
                .unwrap();
            &patch.new_text[range.clone()]
        };
        assert_eq!(mapped("angleLong"), "float value");
        assert_eq!(mapped("sin(angleLong)"), "sin(value)");
        assert_eq!(mapped("sin(angleLong) * 0.5"), "sin(value) * 0.5");
        assert_eq!(mapped("0.5"), "0.5");
    }

    #[test]
    fn extracted_function_round_trips_and_can_be_instanced_again() {
        let source = "// keep\r\nvoid f() { x = 0.01; y = 2.0; }\r\n";
        let inserted = edit(source, "0.01", GraphAction::Insert("multiply")).unwrap();
        assert_eq!(inserted, source.replace("0.01", "(0.01 * 1.0)"));
        let sub = edit(&inserted, "(0.01 * 1.0)", GraphAction::Extract("tuaGain")).unwrap();
        assert_eq!(sub, "// keep\r\nfloat tuaGain(float value)\r\n{\r\n    return (value * 1.0);\r\n}\r\n\r\nvoid f() { x = tuaGain(0.01); y = 2.0; }\r\n");
        let used = edit(&sub, "2.0", GraphAction::Insert("call:tuaGain")).unwrap();
        let graph = shader_graph(&used, None).unwrap();
        let index = graph
            .nodes
            .iter()
            .position(|n| n.function.as_ref().is_some_and(|f| f.reusable))
            .unwrap();
        assert_eq!(
            graph
                .nodes
                .iter()
                .filter(|n| n.callee == Some(index))
                .count(),
            2
        );
        let gain = edit(&used, "(value * 1.0)", GraphAction::Insert("abs")).unwrap();
        assert!(gain.contains("return abs((value * 1.0));"));
        assert!(edit(&used, "1.0", GraphAction::Insert("call:tuaGain")).is_err());
        assert!(edit(&used, "2.0", GraphAction::Extract("tuaGain")).is_err());
    }

    #[test]
    fn palette_preserves_comments_and_rejects_uncertain_contexts() {
        let src = "void f(){ x = 0.1 /*keep*/ + 2.0; }";
        let next = edit(src, "0.1 /*keep*/ + 2.0", GraphAction::Extract("tuaTone")).unwrap();
        assert!(next.contains("return value /*keep*/ + 2.0;"));
        let constant = edit(src, "0.1", GraphAction::Insert("constant")).unwrap();
        assert!(constant.contains("const float tuaValue1 = 0.1; x = tuaValue1 /*keep*/"));
        assert!(edit(src, "0.1", GraphAction::Insert("arbitrary()")).is_err());
        assert!(edit(src, "0.1", GraphAction::Extract("tuaBad()")).is_err());
        for s in [
            "#line 7\nvoid f(){x = 0.1;}",
            "void f(){const float x = 0.1;}",
            "void f(){x = 0.1;",
        ] {
            assert!(edit(s, "0.1", GraphAction::Insert("sin")).is_err());
        }
        let overload =
            "float scale(float v){return v;} float scale(int v){return float(v);} void f(){x=0.1;}";
        assert!(edit(overload, "0.1", GraphAction::Insert("call:scale")).is_err());
    }
}
