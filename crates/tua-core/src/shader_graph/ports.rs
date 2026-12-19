//! Signatures describe authored call operands. An unknown arity, a macro or
//! a user function must never acquire a built-in's editing rules.
use super::GraphNode;
use std::collections::{BTreeMap, BTreeSet};

pub struct Builtin {
    pub title: &'static str,
    pub inputs: &'static [&'static str],
    pub output: &'static str,
    pub scalar_math: bool,
}

pub(super) fn signature(name: &str, arity: usize) -> Option<Builtin> {
    let (title, inputs, output): (_, &'static [&'static str], _) = match (name, arity) {
        ("mat3", 1) => ("Matrix 3", &["Diagonal"], "mat3"),
        ("mat4", 1) => ("Matrix 4", &["Diagonal"], "mat4"),
        ("vec2", 1) => ("Vector 2", &["Value"], "vec2"),
        ("vec2", 2) => ("Vector 2", &["X", "Y"], "vec2"),
        ("vec3", 1) => ("Vector 3", &["Value"], "vec3"),
        ("vec3", 2) => ("Vector 3", &["A", "B"], "vec3"),
        ("vec3", 3) => ("Vector 3", &["X", "Y", "Z"], "vec3"),
        ("vec4", 1) => ("Vector 4", &["Value"], "vec4"),
        ("vec4", 2) => ("Vector 4", &["A", "B"], "vec4"),
        ("vec4", 3) => ("Vector 4", &["A", "B", "C"], "vec4"),
        ("vec4", 4) => ("Vector 4", &["X", "Y", "Z", "W"], "vec4"),
        ("sin", 1) => ("Sine", &["Angle"], "Sine"),
        ("cos", 1) => ("Cosine", &["Angle"], "Cos"),
        ("tan", 1) => ("Tangent", &["Angle"], "Tan"),
        ("asin", 1) => ("Arc sine", &["Value"], "Angle"),
        ("acos", 1) => ("Arc cosine", &["Value"], "Angle"),
        ("atan", 1) => ("Arc tangent", &["Value"], "Angle"),
        ("atan", 2) => ("Arc tangent", &["Y", "X"], "Angle"),
        ("radians", 1) => ("Radians", &["Degrees"], "Rad"),
        ("degrees", 1) => ("Degrees", &["Radians"], "Deg"),
        ("log", 1) => ("Log", &["X"], "Result"),
        ("exp", 1) => ("Exp", &["X"], "Result"),
        ("sign", 1) => ("Sign", &["X"], "Result"),
        ("abs", 1) => ("Absolute", &["Value"], "Result"),
        ("fract", 1) => ("Fraction", &["Value"], "Result"),
        ("floor", 1) => ("Floor", &["Value"], "Result"),
        ("ceil", 1) => ("Ceiling", &["Value"], "Result"),
        ("sqrt", 1) => ("Square root", &["Value"], "Root"),
        ("pow", 2) => ("Power", &["Base", "Power"], "Result"),
        ("min", 2) => ("Minimum", &["A", "B"], "Min"),
        ("max", 2) => ("Maximum", &["A", "B"], "Max"),
        ("mod", 2) => ("Modulo", &["Value", "Divisor"], "Result"),
        ("clamp", 3) => ("Clamp", &["Value", "Min", "Max"], "Result"),
        ("mix", 3) => ("Mix", &["A", "B", "Factor"], "Result"),
        ("step", 2) => ("Step", &["Edge", "Value"], "Result"),
        ("smoothstep", 3) => ("Smoothstep", &["Low", "High", "Value"], "Result"),
        ("length", 1) => ("Length", &["Vector"], "Length"),
        ("normalize", 1) => ("Normalize", &["Vector"], "Unit"),
        ("dot", 2) => ("Dot product", &["A", "B"], "Dot"),
        ("cross", 2) => ("Cross product", &["A", "B"], "Cross"),
        ("distance", 2) => ("Distance", &["A", "B"], "Dist"),
        ("reflect", 2) => ("Reflect", &["Ray", "Normal"], "Ray"),
        ("Texel", 2) => ("Texel", &["Image", "UV"], "Color"),
        ("Texel", 3) => ("Texel", &["Image", "UV", "Bias"], "Color"),
        _ => return None,
    };
    Some(Builtin {
        title,
        inputs,
        output,
        scalar_math: !matches!(
            name,
            "mat3"
                | "mat4"
                | "vec2"
                | "vec3"
                | "vec4"
                | "Texel"
                | "dot"
                | "cross"
                | "normalize"
                | "length"
                | "reflect"
                | "distance"
        ),
    })
}

pub struct Uniform {
    pub name: String,
    pub ty: String,
    pub external: bool,
    pub connectable: bool,
    pub shadowed: BTreeSet<usize>,
}

pub(super) fn uniforms(
    nodes: &mut [GraphNode],
    owners: &[Option<usize>],
    source: &str,
    stages: &[usize],
    safe: bool,
) {
    let mut symbols = BTreeMap::new();
    for (i, node) in nodes.iter_mut().enumerate() {
        if node.kind != "declaration" || node.parent.is_some_and(|p| !stages.contains(&p)) {
            continue;
        }
        let declaration = &source[node.bytes.clone()];
        // Preserve complex initializers and multi-declarator statements as source.
        if !(declaration.starts_with("extern") || declaration.starts_with("uniform"))
            || declaration.contains([',', '='])
        {
            continue;
        }
        let Some(set) = crate::asset::shader_uniforms(declaration) else {
            continue;
        };
        let Some(info) = set.uniforms.into_values().next() else {
            continue;
        };
        let ty = info.detail();
        symbols
            .entry(info.name.clone())
            .and_modify(|slot| *slot = None)
            .or_insert(Some(i));
        node.uniform = Some(Uniform {
            name: info.name,
            external: declaration.starts_with("extern"),
            connectable: safe && matches!(ty.as_str(), "number" | "float"),
            ty,
            shadowed: BTreeSet::new(),
        });
    }
    if !safe || symbols.is_empty() {
        return;
    }
    // Be conservative about nested scopes: any local declaration with the same
    // spelling disables sharing that global throughout the enclosing function.
    for i in 0..nodes.len() {
        let n = &nodes[i];
        let Some(owner) = owners[i] else { continue };
        if n.kind != "identifier"
            || !n
                .parent
                .is_some_and(|p| matches!(nodes[p].kind, "declarator" | "parameter_declaration"))
        {
            continue;
        }
        if nodes[n.parent.unwrap()].kind == "declarator"
            && source[nodes[n.parent.unwrap()].bytes.start..n.bytes.start].contains('=')
        {
            continue;
        }
        if let Some(&Some(decl)) = symbols.get(&source[n.bytes.clone()]) {
            nodes[decl].uniform.as_mut().unwrap().shadowed.insert(owner);
        }
    }
    for i in 0..nodes.len() {
        if let Some(ref mut uniform) = nodes[i].uniform {
            uniform.connectable &= symbols[&uniform.name].is_some();
        }
        let Some(owner) = owners[i] else { continue };
        let n = &nodes[i];
        if n.kind != "identifier"
            || n.macro_invocation
            || !(n.expression_input
                || n.parent.is_some_and(|p| {
                    let parent = &nodes[p];
                    matches!(parent.kind, "return_statement" | "if_statement")
                        || parent.kind == "field_expression" && parent.bytes.start == n.bytes.start
                        || parent.kind == "declarator"
                            && source[parent.bytes.start..n.bytes.start]
                                .trim_end()
                                .ends_with('=')
                }))
        {
            continue;
        }
        let Some(&Some(decl)) = symbols.get(&source[n.bytes.clone()]) else {
            continue;
        };
        if decl < owner
            && !nodes[decl]
                .uniform
                .as_ref()
                .unwrap()
                .shadowed
                .contains(&owner)
        {
            nodes[i].uniform_source = Some(decl);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::shader_graph;

    #[test]
    fn signatures_respect_arity_comments_and_user_definitions() {
        let source = "float cos(float x){return x;} void f(){ x = clamp(sin(/*rad*/ 0.4), 0.0, cos(1.0)); y = sin(1.0, 2.0); }";
        let graph = shader_graph(source, None).unwrap();
        let ops: Vec<_> = graph
            .nodes
            .iter()
            .filter_map(|n| n.builtin.as_ref())
            .collect();
        assert_eq!(ops.len(), 2);
        assert_eq!(ops[0].inputs, ["Value", "Min", "Max"]);
        assert_eq!(ops[1].inputs, ["Angle"]);
        assert!(graph.nodes.iter().any(|n| n.callee == Some(0)));
    }

    #[test]
    fn uniforms_keep_array_types_and_exclude_shadowed_reads() {
        let source = "uniform vec3 colors[2]; extern number time; float a(float time){return sin(time);} float b(){return cos(time);}";
        let graph = shader_graph(source, None).unwrap();
        let first = graph.nodes[0].uniform.as_ref().unwrap();
        assert_eq!(first.ty, "vec3[2]");
        assert!(!first.connectable);
        let usage: Vec<_> = graph
            .nodes
            .iter()
            .filter(|n| n.uniform_source.is_some())
            .collect();
        assert_eq!(usage.len(), 1);
        assert_eq!(usage[0].bytes.start, source.rfind("time").unwrap());
        let macro_graph = shader_graph("#define sin(x) x\nvoid f(){x = sin(1.0);}", None).unwrap();
        assert!(macro_graph.nodes.iter().all(|n| n.builtin.is_none()));
    }
}
