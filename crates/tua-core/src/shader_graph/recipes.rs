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
        include_str!("sdf.glsl"),
        include_str!("pixel.glsl"),
        include_str!("halftone.glsl"),
        include_str!("pattern.glsl"),
        include_str!("noise.glsl"),
        include_str!("random.glsl"),
        include_str!("symmetry.glsl"),
        include_str!("quaternion.glsl"),
        include_str!("complex.glsl"),
        include_str!("depth.glsl"),
        include_str!("effect.glsl"),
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

// Dependency names can prefix other catalog names, e.g. PixelLine and
// PixelLines. Rewrite calls only, preserving the outer declaration.
fn bind_dependency(code: &str, id: &str, name: &str) -> String {
    code.replace(&format!("{}(", RECIPES[id].name), &format!("{name}("))
}

fn calls_declared(recipe: &Recipe, names: &BTreeSet<&str>) -> bool {
    let dependency = recipe.dependency().map(|id| RECIPES[id].name);
    let body = recipe.code.split_once('{').unwrap().1;
    body.match_indices('(').any(|(i, _)| {
        let name = body[..i]
            .rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .next()
            .unwrap();
        Some(name) != dependency && names.contains(name)
    })
}

pub(super) fn pure_call(nodes: &[GraphNode], node: &GraphNode) -> bool {
    node.callee
        .and_then(|d| nodes[d].function.as_ref())
        .is_some_and(|f| {
            f.operation.is_some()
                && f.ports
                    .iter()
                    .all(|p| matches!(p.role.as_str(), "input" | "texture"))
        })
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
    // A user edit to a dependency invalidates the dependent recipe too.
    let mut dependencies = BTreeMap::<&str, Vec<String>>::new();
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
        if let Some((&id, _)) = RECIPES.iter().find(|(_, r)| {
            // Some canonical names already end in a digit (WaterDisplaceV2).
            if !f
                .name
                .strip_prefix(r.name)
                .is_some_and(|tail| tail.bytes().all(|b| b.is_ascii_digit()))
                || calls_declared(r, &functions)
            {
                return false;
            }
            let actual = source[n.bytes.clone()].replace("\r\n", "\n");
            let expected = r.code.replacen(r.name, &f.name, 1);
            if let Some(dep) = r.dependency() {
                dependencies.get(dep).is_some_and(|names| {
                    names
                        .iter()
                        .any(|name| bind_dependency(&expected, dep, name) == actual)
                })
            } else {
                expected == actual
            }
        }) {
            f.operation = Some(id);
            dependencies.entry(id).or_default().push(f.name.clone());
        }
    }
}

impl Recipe {
    fn dependency(&self) -> Option<&'static str> {
        match self.name {
            "tuaLabComplementary" | "tuaLabSplitScheme" | "tuaLabDualScheme" => {
                Some("labColorConvert")
            }
            "tuaGradientNoise" | "tuaVoronoiCells" | "tuaTruchetTiles" => Some("simpleNoise"),
            "tuaHalftoneColor" => Some("halftoneMono"),
            "tuaPixelPointGrid" | "tuaPixelLine" => Some("pixelPoint"),
            "tuaPixelRays" | "tuaPixelPolygon" => Some("pixelRay"),
            "tuaPixelLines" => Some("pixelLine"),
            "tuaSDFSoftBoolean" => Some("sDFBoolean"),
            "tuaFBMNoise" => Some("gradientNoise"),
            "tuaMaskedWaterDisplace" => Some("waterDisplace"),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(super) struct Definitions {
    pub code: Vec<String>,
    names: BTreeMap<&'static str, String>,
}

impl Definitions {
    pub fn dependency_id(name: &str) -> Option<&'static str> {
        RECIPES
            .iter()
            .find_map(|(id, r)| (r.name == name).then_some(*id))
    }

    pub fn remember(&mut self, id: &'static str, name: &str) {
        self.names.insert(id, name.to_owned());
    }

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
        if calls_declared(recipe, &functions) {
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
            if let Some(dep) = recipe.dependency() {
                let dependency = self.resolve(dep, graph, before, used)?.unwrap();
                code = bind_dependency(&code, dep, &dependency);
            }
            self.code.push(code);
            name
        };
        self.names.insert(id, name.clone());
        Ok(Some(name))
    }
}
