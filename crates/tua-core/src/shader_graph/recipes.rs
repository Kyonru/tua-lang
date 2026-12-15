//! Only exact catalog definitions can be treated as known pure operations.
//! A renamed collision is still ordinary, editable GLSL. Never overwrite it.
use super::{operations, GraphNode, ShaderGraph};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

struct Recipe {
    name: &'static str,
    code: &'static str,
}

static RECIPES: LazyLock<BTreeMap<&str, Recipe>> = LazyLock::new(|| {
    let mut recipes = BTreeMap::new();
    for code in [
        include_str!("color.glsl"),
        include_str!("composite.glsl"),
        include_str!("uv.glsl"),
    ]
    .into_iter()
    .flat_map(|file| file.trim().split("\n\n"))
    {
        let name = code
            .split_once('(')
            .unwrap()
            .0
            .split_whitespace()
            .last()
            .unwrap();
        let op = operations()
            .iter()
            .find(|op| name[3..].eq_ignore_ascii_case(op.id))
            .unwrap();
        recipes.insert(op.id, Recipe { name, code });
    }
    recipes
});

fn declares(node: &GraphNode, nodes: &[GraphNode]) -> bool {
    node.kind == "identifier"
        && node.parent.is_some_and(|p| {
            matches!(
                nodes[p].kind,
                "function_declarator" | "declarator" | "parameter_declaration"
            )
        })
}

fn calls_declared(code: &str, names: &BTreeSet<&str>) -> bool {
    let body = code.split_once('{').unwrap().1;
    body.match_indices('(').any(|(i, _)| {
        let name = body[..i]
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap();
        name != "tuaLabColorConvert" && names.contains(name)
    })
}

pub(super) fn pure_call(nodes: &[GraphNode], node: &GraphNode) -> bool {
    node.callee
        .and_then(|d| nodes[d].function.as_ref())
        .is_some_and(|f| f.operation.is_some() && f.ports.iter().all(|p| p.role == "input"))
}

pub(super) fn identify(nodes: &mut [GraphNode], source: &str) {
    let mut functions = BTreeSet::new();
    let mut declarations = BTreeMap::new();
    for n in nodes.iter().filter(|n| declares(n, nodes)) {
        if n.parent
            .is_some_and(|p| nodes[p].kind == "function_declarator")
        {
            functions.insert(&source[n.bytes.clone()]);
        }
        *declarations.entry(&source[n.bytes.clone()]).or_insert(0) += 1;
    }
    // Scheme definitions depend on a specific earlier conversion. A user
    // edit to that conversion also invalidates the dependent recipe.
    let mut conversions = Vec::<String>::new();
    for n in nodes {
        let Some(f) = n
            .function
            .as_mut()
            .filter(|f| f.helper && f.name.starts_with("tua"))
        else {
            continue;
        };
        if declarations.get(f.name.as_str()) != Some(&1) {
            continue;
        }
        let base = f.name.trim_end_matches(|c: char| c.is_ascii_digit());
        if let Some((&id, _)) = RECIPES.iter().find(|(_, r)| {
            if r.name != base || calls_declared(r.code, &functions) {
                return false;
            }
            let actual = source[n.bytes.clone()].replace("\r\n", "\n");
            let expected = r.code.replacen(r.name, &f.name, 1);
            if r.needs_conversion() {
                conversions
                    .iter()
                    .any(|name| expected.replace("tuaLabColorConvert", name) == actual)
            } else {
                expected == actual
            }
        }) {
            f.operation = Some(id);
            if id == "labColorConvert" {
                conversions.push(f.name.clone());
            }
        }
    }
}

impl Recipe {
    fn needs_conversion(&self) -> bool {
        self.name != "tuaLabColorConvert" && self.code.contains("tuaLabColorConvert(")
    }
}

#[derive(Default)]
pub(super) struct Definitions {
    pub code: Vec<String>,
    names: BTreeMap<&'static str, String>,
}

impl Definitions {
    pub fn contains(&self, name: &str) -> bool {
        self.names.values().any(|n| n == name)
    }

    pub fn resolve(
        &mut self,
        id: &'static str,
        graph: &ShaderGraph,
        before: usize,
        used: &mut BTreeSet<String>,
    ) -> Result<Option<String>, &'static str> {
        let Some(recipe) = RECIPES.get(id) else {
            return Ok(None);
        };
        if let Some(name) = self.names.get(id) {
            return Ok(Some(name.clone()));
        }
        // A user overload could silently change the meaning of a builtin.
        let functions = graph
            .nodes
            .iter()
            .filter_map(|n| n.function.as_ref().map(|f| f.name.as_str()))
            .collect();
        if calls_declared(recipe.code, &functions) {
            return Err("A declared function conflicts with a shader operation.");
        }
        let existing = graph
            .nodes
            .iter()
            .filter(|n| n.bytes.end <= before)
            .filter_map(|n| n.function.as_ref())
            .find(|f| f.operation == Some(id));
        let name = if let Some(f) = existing {
            f.name.clone()
        } else {
            let mut name = recipe.name.to_string();
            let mut suffix = 2;
            while !used.insert(name.clone()) {
                name = format!("{}{suffix}", recipe.name);
                suffix += 1;
            }
            let mut code = recipe.code.replacen(recipe.name, &name, 1);
            if recipe.needs_conversion() {
                let conversion = self
                    .resolve("labColorConvert", graph, before, used)?
                    .unwrap();
                code = code.replace("tuaLabColorConvert", &conversion);
            }
            self.code.push(code);
            name
        };
        self.names.insert(id, name.clone());
        Ok(Some(name))
    }
}
