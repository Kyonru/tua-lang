//! Bake the shared, renderer-independent coordinate representation for authored levels.
#[path = "level_ldtk.rs"]
mod ldtk;
#[path = "level_paint.rs"]
mod paint;
use super::{pipeline_error, AssetPipelineConfig, Diagnostic, ImportManifest, MANIFEST_VERSION};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use tua_core::ProjectLanguage;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Level {
    version: u32,
    width: u32,
    height: u32,
    origin: Origin,
    units_per_cell: f64,
    #[serde(default)]
    markers: Vec<Marker>,
    #[serde(default)]
    seed: u32,
    props: Option<paint::Layer>,
    cover: Option<paint::Layer>,
    ldtk: Option<ldtk::Source>,
    #[serde(skip)]
    paths: BTreeMap<String, Vec<[f64; 2]>>,
    height_map: Option<paint::HeightMap>,
    corner_heights: Option<Vec<Vec<f64>>>,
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
    #[serde(skip)]
    offset: Option<[f64; 2]>,
    #[serde(skip)]
    heading: Option<f64>,
    #[serde(skip)]
    numbers: BTreeMap<String, f64>,
    #[serde(skip)]
    points: Option<Vec<[f64; 2]>>,
}

// Restrict fixture keys to portable authoring identifiers, also safe as quoted Lua strings.
fn key(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.:".contains(&b))
}

fn bake(
    source: &[u8],
    root: &Path,
    inputs: &[PathBuf],
    language: ProjectLanguage,
) -> Result<(String, String, String), String> {
    let mut level: Level = serde_json::from_slice(source).map_err(|e| e.to_string())?;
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
    let mut report = format!(
        "Grid {} x {}, {} world units/cell, origin ({}, {}), columns +X, rows +Z\n",
        level.width, level.height, level.units_per_cell, level.origin.x, level.origin.z
    );
    for (role, layer) in [("props", &level.props), ("cover", &level.cover)] {
        if let Some(layer) = layer {
            writeln!(report, "{role}: {}", layer.source).unwrap();
        }
    }
    if let Some(map) = &level.height_map {
        writeln!(
            report,
            "heightMap: {} ({} to {})",
            map.source, map.min, map.max
        )
        .unwrap();
    }
    let ldtk = level.ldtk.take();
    let has_numbers = ldtk.as_ref().is_some_and(ldtk::Source::has_numbers);
    if let Some(source) = &ldtk {
        source.describe(&mut report);
        source.validate_owners(&level)?;
    }
    let legend = paint::read(&mut level, root, inputs)?;
    if let Some(source) = ldtk {
        source.read(&mut level, root, inputs)?;
    }
    if level.corner_heights.as_ref().is_some_and(|rows| {
        rows.len() as u64 != u64::from(level.height) + 1
            || rows
                .iter()
                .any(|r| r.len() as u64 != u64::from(level.width) + 1)
    }) {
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
    let mut module = String::from(match language {
        ProjectLanguage::Legacy => "type Placement = { id: string, x: number, z: number, headingDegrees?: number, points?: { x: number, z: number }[]",
        ProjectLanguage::Luau => "type Placement = { id: string, x: number, z: number, headingDegrees: number?, points: { { x: number, z: number } }?",
    });
    if has_numbers {
        module.push_str(match language {
            ProjectLanguage::Legacy => ", numbers?: { [string]: number }",
            ProjectLanguage::Luau => ", numbers: { [string]: number }?",
        });
    }
    module.push_str(match language {
        ProjectLanguage::Legacy => {
            " }\ntype Placements = Placement[]\nlocal groups: { [string]: Placements } = {\n"
        }
        ProjectLanguage::Luau => {
            " }\ntype Placements = { Placement }\nlocal groups: { [string]: Placements? } = {\n"
        }
    });
    report.push_str(&legend);
    writeln!(report, "Placements: {}", level.markers.len()).unwrap();
    for (kind, markers) in groups {
        writeln!(report, "  {kind}: {}", markers.len()).unwrap();
        writeln!(module, "  [\"{kind}\"] = {{").unwrap();
        for marker in markers {
            let [ox, oz] = marker.offset.unwrap_or([0.5, 0.5]);
            let x = level.origin.x + (f64::from(marker.column) + ox) * level.units_per_cell;
            let z = level.origin.z + (f64::from(marker.row) + oz) * level.units_per_cell;
            write!(module, "    {{ id = \"{}\", x = {x}, z = {z}", marker.id).unwrap();
            if let Some(value) = marker.heading {
                write!(module, ", headingDegrees = {value}").unwrap();
            }
            if !marker.numbers.is_empty() {
                module.push_str(", numbers = {");
                for (name, value) in &marker.numbers {
                    write!(module, "[\"{name}\"] = {value},").unwrap();
                }
                module.push('}');
            }
            if let Some(points) = &marker.points {
                module.push_str(", points = {");
                for [x, z] in points {
                    write!(module, "{{ x = {x}, z = {z} }},").unwrap();
                }
                module.push('}');
            }
            module.push_str(" },\n");
        }
        module.push_str("  },\n");
    }
    module.push_str(match language {
        ProjectLanguage::Legacy => "}\nlocal heights: number[] = {\n",
        ProjectLanguage::Luau => "}\nlocal heights: { number } = {\n",
    });
    for row in level.corner_heights.unwrap_or_default() {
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
    if !level.paths.is_empty() {
        module.push_str("type Segment = { x: number, z: number, dx: number, dz: number, start: number, stop: number }\n");
        module.push_str(match language {
            ProjectLanguage::Legacy => "type Segments = Segment[]\n",
            ProjectLanguage::Luau => "type Segments = { Segment }\n",
        });
        module.push_str(include_str!("level_path.tua"));
        module.push_str(match language {
            ProjectLanguage::Legacy => "local paths = {\n",
            ProjectLanguage::Luau => "local paths: { [string]: typeof(makePath({}))? } = {\n",
        });
        for (name, points) in &level.paths {
            writeln!(module, "  [\"{name}\"] = makePath({{").unwrap();
            let mut start = 0.0;
            for pair in points.windows(2) {
                let [x, z] = pair[0];
                let dx = pair[1][0] - x;
                let dz = pair[1][1] - z;
                let length = dx.hypot(dz);
                let stop = start + length;
                if !stop.is_finite() || stop <= start {
                    return Err(format!("invalid segment length for path {name:?}"));
                }
                writeln!(
                    module,
                    "    {{ x = {x}, z = {z}, dx = {}, dz = {}, start = {start}, stop = {stop} }},",
                    dx / length,
                    dz / length
                )
                .unwrap();
                start = stop;
            }
            writeln!(
                report,
                "Path {name}: {} points, {start:.2} world units",
                points.len()
            )
            .unwrap();
            module.push_str("  }),\n");
        }
        module.push_str("}\nlocal function path(_, name: string)\n  return assert(paths[name], \"unknown level path: \" .. name)\nend\n");
    } else {
        module.push_str("local function path(_, name: string)\n  error(\"unknown level path: \" .. name)\nend\n");
    }
    module.push_str(include_str!("level_loader.tua"));
    Ok((module, legend, report))
}

pub(super) fn execute(
    cwd: &Path,
    pipeline: &AssetPipelineConfig,
    inputs: &[PathBuf],
    output: &Path,
    language: ProjectLanguage,
) -> Result<ImportManifest, Vec<Diagnostic>> {
    let manifests: Vec<_> = inputs
        .iter()
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .collect();
    let [input] = manifests.as_slice() else {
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
    let (module, legend, report) =
        bake(&source, input.parent().unwrap(), inputs, language).map_err(fail)?;
    fs::write(output.join("level-info.txt"), report).map_err(|e| fail(e.to_string()))?;
    let mut outputs = vec!["level.tua".into(), "level-info.txt".into()];
    if !legend.is_empty() {
        fs::write(output.join("palette.txt"), legend).map_err(|e| fail(e.to_string()))?;
        outputs.push("palette.txt".into());
    }
    fs::write(output.join("level.tua"), module).map_err(|e| fail(e.to_string()))?;
    Ok(ImportManifest {
        version: MANIFEST_VERSION,
        outputs,
        diagnostics: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::bake;
    use serde_json::json;
    use tua_core::ProjectLanguage;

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
            let err = bake(
                &serde_json::to_vec(&source).unwrap(),
                std::path::Path::new("."),
                &[],
                ProjectLanguage::Legacy,
            )
            .unwrap_err();
            assert!(err.contains(message), "{err}");
        }
    }
}
