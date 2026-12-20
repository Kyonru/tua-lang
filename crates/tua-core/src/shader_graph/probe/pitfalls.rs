//! GLSL that different graphics cards may draw differently: variables read
//! before they have a value, and divisions by an input that can be 0.
//!
//! Only certain cases are reported. Code this reader does not follow, such as
//! a macro that mentions the variable, counts as setting it.
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

/// A local variable that is read before anything sets it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Unset {
    /// Line of the declaration, from 1.
    pub line: usize,
    pub name: String,
    /// The declaration with a starting value.
    pub fix: String,
    /// Where the starting value goes, and its text.
    #[serde(skip)]
    pub insert: (usize, String),
}

/// Where the shader divides by an input.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Divides {
    pub line: usize,
    /// Components it divides by, such as `xy`. All when empty.
    pub parts: String,
}

enum Use {
    Set,
    Read,
}

struct Reader<'a> {
    source: &'a str,
    /// The author's functions, with the positions of `out` and `inout`.
    functions: BTreeMap<&'a str, BTreeSet<usize>>,
    macros: BTreeMap<&'a str, &'a str>,
}

pub(super) fn children(node: Node<'_>) -> Vec<Node<'_>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|n| n.kind() != "comment")
        .collect()
}

pub(super) fn field<'t>(node: Node<'t>, name: &str) -> Option<Node<'t>> {
    node.child_by_field_name(name)
}

pub(super) fn line(node: Node<'_>) -> usize {
    node.start_position().row + 1
}

pub(super) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
}

pub(super) fn every<'t>(root: Node<'t>, visit: &mut dyn FnMut(Node<'t>)) {
    visit(root);
    for child in children(root) {
        every(child, visit);
    }
}

impl<'a> Reader<'a> {
    fn new(source: &'a str, root: Node<'_>) -> Self {
        let mut reader = Reader {
            source,
            functions: BTreeMap::new(),
            macros: BTreeMap::new(),
        };
        every(root, &mut |node| match node.kind() {
            "function_declarator" => {
                let Some(name) = field(node, "name") else {
                    return;
                };
                let parameters = field(node, "parameters").map(children).unwrap_or_default();
                let outputs = parameters
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        words(&source[n.byte_range()]).any(|w| matches!(w, "out" | "inout"))
                    })
                    .map(|(i, _)| i);
                reader
                    .functions
                    .entry(&source[name.byte_range()])
                    .or_default()
                    .extend(outputs);
            }
            "preproc_def" | "preproc_function_def" => {
                if let (Some(name), Some(value)) = (field(node, "name"), field(node, "value")) {
                    reader
                        .macros
                        .insert(&source[name.byte_range()], &source[value.byte_range()]);
                }
            }
            _ => {}
        });
        reader
    }

    fn text(&self, node: Node<'_>) -> &'a str {
        &self.source[node.byte_range()]
    }

    /// What happens first to `name` inside `node`, in the order it runs.
    fn first(&self, node: Node<'_>, name: &str) -> Option<Use> {
        let in_order = |nodes: &[Option<Node<'_>>]| {
            nodes
                .iter()
                .flatten()
                .find_map(|&node| self.first(node, name))
        };
        match node.kind() {
            "identifier" => {
                let text = self.text(node);
                if text == name {
                    Some(Use::Read)
                } else {
                    let body = self.macros.get(text)?;
                    words(body).any(|w| w == name).then_some(Use::Set)
                }
            }
            "assignment_expression" => {
                let left = field(node, "left")?;
                let plain = field(node, "operator").is_none_or(|n| self.text(n) == "=");
                if let Some(found) = in_order(&[field(node, "right")]) {
                    return Some(found);
                }
                // `v.x = 1.0` sets a part, which is how many shaders start one.
                let mut target = left;
                while matches!(target.kind(), "field_expression" | "subscript_expression") {
                    target = field(target, "argument")?;
                }
                if plain && target.kind() == "identifier" && self.text(target) == name {
                    return Some(Use::Set);
                }
                self.first(left, name)
            }
            "function_call" => {
                let callee = field(node, "function").map_or("", |n| self.text(n));
                let arguments = field(node, "arguments").map(children).unwrap_or_default();
                let outputs = self.functions.get(callee);
                for (i, &argument) in arguments.iter().enumerate() {
                    let sets = self.macros.contains_key(callee)
                        || outputs.is_some_and(|outputs| outputs.contains(&i));
                    match self.first(argument, name) {
                        Some(_) if sets => return Some(Use::Set),
                        Some(found) => return Some(found),
                        None => {}
                    }
                }
                None
            }
            "for_statement" => in_order(&[
                field(node, "initializer"),
                field(node, "condition"),
                field(node, "body"),
                field(node, "update"),
            ]),
            "do_statement" => in_order(&[field(node, "body"), field(node, "condition")]),
            "if_statement" | "conditional_expression" | "preproc_if" | "preproc_ifdef" => {
                let parts = children(node);
                let (first, rest) = parts.split_first()?;
                if let Some(found) = self.first(*first, name) {
                    return Some(found);
                }
                let found: Vec<_> = rest.iter().filter_map(|&n| self.first(n, name)).collect();
                // Only code that reads it in every branch that uses it counts.
                if found.iter().any(|f| matches!(f, Use::Set)) {
                    return Some(Use::Set);
                }
                found.into_iter().next()
            }
            "compound_statement" | "statement_list" => {
                for child in children(node) {
                    if let Some(found) = self.first(child, name) {
                        return Some(found);
                    }
                    if child.kind() == "local_declaration" && self.declares(child, name) {
                        // The rest of the block uses another variable.
                        return None;
                    }
                }
                None
            }
            "declarator" => in_order(&[field(node, "value")]),
            "field_expression" => in_order(&[field(node, "argument")]),
            "type" | "type_specifier" => None,
            _ => children(node)
                .into_iter()
                .find_map(|child| self.first(child, name)),
        }
    }

    fn declares(&self, declaration: Node<'_>, name: &str) -> bool {
        children(declaration)
            .into_iter()
            .flat_map(children)
            .filter_map(|n| field(n, "name"))
            .any(|n| self.text(n) == name)
    }

    fn unset(&self, declaration: Node<'_>, found: &mut Vec<Unset>) {
        let Some(list) = children(declaration).into_iter().next() else {
            return;
        };
        let declarators = children(list);
        let Some(ty) = declarators
            .first()
            .and_then(|n| children(*n).into_iter().find(|n| n.kind() == "type"))
        else {
            return;
        };
        let ty = self.text(ty);
        let base = ty.split_whitespace().last().unwrap_or_default();
        let zero = match base {
            "float" | "number" => "0.0".to_owned(),
            "int" => "0".to_owned(),
            "bool" => "false".to_owned(),
            "vec2" | "vec3" | "vec4" | "mat2" | "mat3" | "mat4" => format!("{base}(0.0)"),
            "ivec2" | "ivec3" | "ivec4" => format!("{base}(0)"),
            _ => return,
        };
        for (i, &declarator) in declarators.iter().enumerate() {
            let Some(name) = field(declarator, "name") else {
                continue;
            };
            let array = children(declarator)
                .iter()
                .any(|n| n.kind() == "array_specifier");
            if field(declarator, "value").is_some() || array {
                continue;
            }
            let name = self.text(name);
            // What runs after it: the rest of this declaration, then the rest
            // of its block or of its loop.
            let mut after = declarators[i + 1..].to_vec();
            let Some(parent) = declaration.parent() else {
                continue;
            };
            if parent.kind() == "for_statement" {
                after.extend(
                    ["condition", "body", "update"]
                        .iter()
                        .filter_map(|part| field(parent, part)),
                );
            } else {
                after.extend(
                    children(parent)
                        .into_iter()
                        .filter(|n| n.start_byte() >= declaration.end_byte()),
                );
            }
            let first = after.into_iter().find_map(|n| {
                let shadowed = n.kind() == "local_declaration" && self.declares(n, name);
                self.first(n, name).or(shadowed.then_some(Use::Set))
            });
            if matches!(first, Some(Use::Read)) {
                found.push(Unset {
                    line: line(declarator),
                    name: name.to_owned(),
                    fix: format!("{base} {name} = {zero};"),
                    insert: (declarator.end_byte(), format!(" = {zero}")),
                });
            }
        }
    }

    /// Names a value is multiplied from: it is 0 when one of them is.
    fn factors(&self, node: Node<'_>, parts: &str, found: &mut Vec<(String, String)>) {
        match node.kind() {
            "identifier" => found.push((self.text(node).to_owned(), parts.to_owned())),
            "field_expression" => {
                let parts = field(node, "field").map_or("", |n| self.text(n));
                if let Some(of) = field(node, "argument") {
                    self.factors(of, parts, found);
                }
            }
            "parenthesized_expression" => {
                for child in children(node) {
                    self.factors(child, parts, found);
                }
            }
            "unary_expression" => {
                if let Some(of) = field(node, "argument") {
                    self.factors(of, parts, found);
                }
            }
            "binary_expression" if field(node, "operator").is_some_and(|n| self.text(n) == "*") => {
                for side in ["left", "right"] {
                    if let Some(side) = field(node, side) {
                        self.factors(side, "", found);
                    }
                }
            }
            // vec2(size.x, size.y) and float(count).
            "function_call"
                if field(node, "function").is_some_and(|n| n.kind() == "type_specifier") =>
            {
                for argument in field(node, "arguments").map(children).unwrap_or_default() {
                    self.factors(argument, "", found);
                }
            }
            _ => {}
        }
    }
}

/// Variables read before they have a value, and the first division by each
/// name, in source order.
pub(in crate::shader_graph) fn find(source: &str) -> (Vec<Unset>, BTreeMap<String, Divides>) {
    let Ok(tree) = super::super::parse(source) else {
        return Default::default();
    };
    let root = tree.root_node();
    let reader = Reader::new(source, root);
    let (mut unset, mut divides) = (Vec::new(), BTreeMap::new());
    every(root, &mut |node| {
        let divisor = match node.kind() {
            "local_declaration" => {
                reader.unset(node, &mut unset);
                return;
            }
            "binary_expression" | "assignment_expression"
                if field(node, "operator")
                    .is_some_and(|n| matches!(reader.text(n), "/" | "/=")) =>
            {
                field(node, "right")
            }
            "function_call" if field(node, "function").is_some_and(|n| reader.text(n) == "mod") => {
                field(node, "arguments").and_then(|n| children(n).into_iter().nth(1))
            }
            _ => None,
        };
        let Some(divisor) = divisor else { return };
        let mut found = Vec::new();
        reader.factors(divisor, "", &mut found);
        for (name, parts) in found {
            divides.entry(name).or_insert(Divides {
                line: line(divisor),
                parts,
            });
        }
    });
    (unset, divides)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unset(body: &str) -> Vec<String> {
        let source = format!("#define SET(v) v = 1.0\nvoid fill(out float a, float b) {{ a = b; }}\nfloat f(float p) {{\n{body}\n}}\n");
        find(&source)
            .0
            .into_iter()
            .map(|u| format!("{}: {}", u.line, u.fix))
            .collect()
    }

    #[test]
    fn variables_read_before_a_value_are_reported_where_they_are_declared() {
        assert_eq!(
            unset("for (float i; i < 4.0; i++) { p += 1.0; }\nreturn p;"),
            ["4: float i = 0.0;"]
        );
        assert_eq!(
            unset("vec3 sum;\nif (p > 1.0) { for (int i = 0; i < 3; i++) { sum += p; } }\nreturn sum.x;"),
            ["4: vec3 sum = vec3(0.0);"]
        );
        assert_eq!(unset("float a, b = a;\nreturn b;"), ["4: float a = 0.0;"]);
        assert_eq!(
            unset("float a;\nfill(p, a);\nreturn a;"),
            ["4: float a = 0.0;"]
        );
    }

    #[test]
    fn variables_that_something_sets_first_are_not_reported() {
        for body in [
            "float a;\na = p;\nreturn a;",
            "float a;\nif (p > 1.0) a = p; else a = 2.0;\nreturn a;",
            "float a;\nif (p > 1.0) { a = p; }\nreturn a;",
            "vec2 v;\nv.x = p;\nv.y = v.x;\nreturn v.x;",
            "float a;\nfill(a, p);\nreturn a;",
            "float a;\nSET(a);\nreturn a;",
            "float a;\n#ifdef X\na = 1.0;\n#else\na = 2.0;\n#endif\nreturn a;",
            "float a;\n{ float a = p; p = a; }\na = p;\nreturn a;",
            "float k;\nfor (float i = 0.0; i < 4.0; i += k) { k = 1.0; }\nreturn k;",
            "float a[2];\nreturn a[0];",
            "float unused;\nreturn p;",
        ] {
            assert!(unset(body).is_empty(), "{body}");
        }
    }

    #[test]
    fn divisions_name_the_input_and_its_components() {
        let source = "extern vec2 size;\nextern float n, safe, time;\nvoid f(vec2 uv) {\n  uv = uv / (3.0 * size.x);\n  uv /= vec2(n, 1.0);\n  uv /= safe + 1.0;\n  uv /= max(safe, 1.0);\n  uv = mod(uv, size);\n  uv = size / 2.0 * time;\n}\n";
        let found = find(source).1;
        assert_eq!(
            found.get("size"),
            Some(&Divides {
                line: 4,
                parts: "x".into()
            })
        );
        assert_eq!(
            found.get("n"),
            Some(&Divides {
                line: 5,
                parts: String::new()
            })
        );
        assert!(!found.contains_key("safe") && !found.contains_key("time"));
    }
}
