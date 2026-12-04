//! Bake the shared, renderer-independent coordinate representation for authored levels.
use super::{pipeline_error, AssetPipelineConfig, Diagnostic, ImportManifest, MANIFEST_VERSION};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Level {
    version: u32,
    width: u32,
    height: u32,
    origin: Origin,
    units_per_cell: f64,
    markers: Vec<Marker>,
    corner_heights: Vec<Vec<f64>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Origin {
    x: f64,
    z: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Marker {
    id: String,
    prefab: String,
    column: u32,
    row: u32,
}

// Restrict fixture keys to portable authoring identifiers, also safe as quoted Lua strings.
fn key(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.:".contains(&b))
}

fn bake(source: &[u8]) -> Result<String, String> {
    let level: Level = serde_json::from_slice(source).map_err(|e| e.to_string())?;
    if level.version != 1 {
        return Err(format!("unsupported level version {}", level.version));
    }
    if level.width == 0 || level.height == 0 || level.units_per_cell <= 0.0 {
        return Err("width, height and unitsPerCell must be positive".into());
    }
    if !(level.origin.x + f64::from(level.width) * level.units_per_cell).is_finite()
        || !(level.origin.z + f64::from(level.height) * level.units_per_cell).is_finite()
    {
        return Err("world bounds exceed numeric range".into());
    }
    if level.corner_heights.len() as u64 != u64::from(level.height) + 1
        || level
            .corner_heights
            .iter()
            .any(|r| r.len() as u64 != u64::from(level.width) + 1)
    {
        return Err("cornerHeights needs height + 1 rows of width + 1 samples".into());
    }

    let mut groups = BTreeMap::<&str, Vec<&Marker>>::new();
    let mut ids = BTreeSet::new();
    for marker in &level.markers {
        if !key(&marker.id) || !key(&marker.prefab) {
            return Err(format!("invalid marker ID or prefab in {:?}", marker.id));
        }
        if !ids.insert(&marker.id) {
            return Err(format!("duplicate marker ID {:?}", marker.id));
        }
        if marker.column >= level.width || marker.row >= level.height {
            return Err(format!("marker {:?} is outside the cell grid", marker.id));
        }
        groups.entry(&marker.prefab).or_default().push(marker);
    }
    let mut module = String::from("type Placement = { id: string, x: number, z: number }\nlocal groups: { [string]: Placement[] } = {\n");
    for (kind, markers) in groups {
        writeln!(module, "  [\"{kind}\"] = {{").unwrap();
        for marker in markers {
            let x = level.origin.x + (f64::from(marker.column) + 0.5) * level.units_per_cell;
            let z = level.origin.z + (f64::from(marker.row) + 0.5) * level.units_per_cell;
            writeln!(
                module,
                "    {{ id = \"{}\", x = {x}, z = {z} }},",
                marker.id
            )
            .unwrap();
        }
        module.push_str("  },\n");
    }
    module.push_str("}\nlocal heights: number[] = {\n");
    for row in level.corner_heights {
        for value in row {
            write!(module, "{value}, ").unwrap();
        }
        module.push('\n');
    }
    writeln!(
        module,
        "}}\nlocal width, height = {}, {}",
        level.width, level.height
    )
    .unwrap();
    writeln!(
        module,
        "local originX, originZ, spacing = {}, {}, {}",
        level.origin.x, level.origin.z, level.units_per_cell
    )
    .unwrap();
    module.push_str(include_str!("level_loader.tua"));
    Ok(module)
}

pub(super) fn execute(
    cwd: &Path,
    pipeline: &AssetPipelineConfig,
    inputs: &[PathBuf],
    output: &Path,
) -> Result<ImportManifest, Vec<Diagnostic>> {
    let [input] = inputs else {
        return Err(vec![pipeline_error(
            cwd,
            pipeline,
            "level expects one JSON manifest",
        )]);
    };
    let fail = |message: String| {
        vec![pipeline_error(
            cwd,
            pipeline,
            format!("{}: {message}", input.display()),
        )]
    };
    let source = fs::read(input).map_err(|e| fail(e.to_string()))?;
    let module = bake(&source).map_err(fail)?;
    fs::write(output.join("level.tua"), module).map_err(|e| fail(e.to_string()))?;
    Ok(ImportManifest {
        version: MANIFEST_VERSION,
        outputs: vec!["level.tua".into()],
        diagnostics: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::bake;
    use serde_json::json;

    #[test]
    fn rejects_ambiguous_coordinates_and_identities() {
        let marker = json!({"id":"a", "prefab":"oak", "column":0, "row":0});
        let valid = json!({
            "version":1, "width":1, "height":1, "unitsPerCell":2.5,
            "origin":{"x":-3,"z":11}, "markers":[marker.clone()],
            "cornerHeights":[[0,0],[7,0]]
        });
        for (field, value, message) in [
            ("version", json!(2), "unsupported level version"),
            ("unitsPerCell", json!(0), "must be positive"),
            ("cornerHeights", json!([[0], [7]]), "width + 1"),
            (
                "markers",
                json!([marker.clone(), marker]),
                "duplicate marker ID",
            ),
            (
                "markers",
                json!([{"id":"b","prefab":"oak","column":1,"row":0}]),
                "outside the cell grid",
            ),
        ] {
            let mut source = valid.clone();
            source[field] = value;
            let err = bake(&serde_json::to_vec(&source).unwrap()).unwrap_err();
            assert!(err.contains(message), "{err}");
        }
    }
}
