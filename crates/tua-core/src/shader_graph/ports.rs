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

/// Whether a call builds a value of a built-in type, such as `mat3(a, b, c)`.
/// GLSL does not let a shader redefine these names.
pub(super) fn constructor(call: &str) -> bool {
    let name = super::macros::name(call);
    let sized = |prefix: &str| {
        let size = name.strip_prefix(prefix);
        size.is_some_and(|s| matches!(s, "2" | "3" | "4"))
    };
    matches!(name, "float" | "int" | "uint" | "bool")
        || ["vec", "ivec", "uvec", "bvec", "mat"]
            .iter()
            .any(|p| sized(p))
}

pub(super) fn signature(name: &str, arity: usize) -> Option<Builtin> {
    let (title, inputs, output): (_, &'static [&'static str], _) = match (name, arity) {
        ("float", 1) => ("To float", &["Value"], "float"),
        ("int", 1) => ("To int", &["Value"], "int"),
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
            "float"
                | "int"
                | "mat3"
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
    /// Functions where the name means something else or does not exist.
    pub shadowed: BTreeSet<usize>,
    /// The ones that cannot see it, because it belongs to a stage.
    pub outside: BTreeSet<usize>,
}

pub(super) fn uniforms(
    nodes: &mut [GraphNode],
    owners: &[Option<usize>],
    source: &str,
    stages: &[usize],
    safe: bool,
) {
    let mut symbols: BTreeMap<String, Vec<usize>> = BTreeMap::new();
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
        symbols.entry(info.name.clone()).or_default().push(i);
        node.uniform = Some(Uniform {
            name: info.name,
            external: declaration.starts_with("extern"),
            connectable: safe && matches!(ty.as_str(), "number" | "float"),
            ty,
            shadowed: BTreeSet::new(),
            outside: BTreeSet::new(),
        });
    }
    for &i in symbols.values().flatten() {
        let outside = super::wires::outside(nodes, owners, source, i);
        let uniform = nodes[i].uniform.as_mut().expect("collected above");
        uniform.shadowed.clone_from(&outside);
        uniform.outside = outside;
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
        let name = &source[n.bytes.clone()];
        for &decl in symbols.get(name).into_iter().flatten() {
            let uniform = nodes[decl].uniform.as_mut().unwrap();
            uniform.shadowed.insert(owner);
            uniform.outside.remove(&owner);
        }
    }
    // One declaration in each stage block is the usual way to share a uniform.
    // Two that reach the same stage are ambiguous.
    for all in symbols.values_mut() {
        let blocks: BTreeSet<_> = all
            .iter()
            .map(|&i| super::wires::block(nodes, source, i))
            .collect();
        if all.len() > 1 && (blocks.len() < all.len() || blocks.contains(&None)) {
            for i in std::mem::take(all) {
                nodes[i].uniform.as_mut().unwrap().connectable = false;
            }
        }
    }
    for i in 0..nodes.len() {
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
        let visible = |&&decl: &&usize| {
            let uniform = nodes[decl].uniform.as_ref().unwrap();
            decl < owner && !uniform.shadowed.contains(&owner)
        };
        let name = &source[n.bytes.clone()];
        let decl = symbols.get(name).and_then(|all| all.iter().find(visible));
        if let Some(&decl) = decl {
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
