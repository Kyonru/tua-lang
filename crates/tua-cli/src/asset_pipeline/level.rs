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

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Level {
    version: u32,
    /// Cells across and down. A height map gives them, one pixel per corner.
    #[serde(rename = "width")]
    given_width: Option<u32>,
    #[serde(rename = "height")]
    given_height: Option<u32>,
    #[serde(skip)]
    width: u32,
    #[serde(skip)]
    height: u32,
    /// The grid's upper-left corner. Without one, the grid is centered on the
    /// world origin, as Scene3D centers a height map.
    #[serde(rename = "origin")]
    given_origin: Option<Origin>,
    #[serde(skip)]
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
    #[serde(skip)]
    height_image: Option<paint::HeightImage>,
    corner_heights: Option<Vec<Vec<f64>>>,
}

#[derive(Default, Deserialize)]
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
    refs: BTreeMap<String, String>,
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

/// Settle the grid's size and origin. A height map has one pixel per grid
/// corner, so it gives the size; a size in the manifest must agree with it.
fn resolve_grid(level: &mut Level, corners: Option<(usize, usize)>) -> Result<(), String> {
    let (width, height) = match corners {
        Some((columns, rows)) => {
            if columns < 2 || rows < 2 {
                return Err("heightMap needs at least 2 x 2 pixels, one per grid corner".into());
            }
            let cells = (
                u32::try_from(columns - 1).map_err(|e| e.to_string())?,
                u32::try_from(rows - 1).map_err(|e| e.to_string())?,
            );
            if level.given_width.is_some_and(|w| w != cells.0)
                || level.given_height.is_some_and(|h| h != cells.1)
            {
                return Err(format!(
                    "heightMap has {columns} x {rows} pixels, one per grid corner, which makes {} x {} cells: set width {} and height {}, or leave both out",
                    cells.0, cells.1, cells.0, cells.1
                ));
            }
            cells
        }
        None => match (level.given_width, level.given_height) {
            (Some(width), Some(height)) => (width, height),
            _ => return Err("width and height are required without a heightMap".into()),
        },
    };
    if width == 0 || height == 0 || level.units_per_cell <= 0.0 {
        return Err("width, height and unitsPerCell must be positive".into());
    }
    level.width = width;
    level.height = height;
    level.origin = level.given_origin.take().unwrap_or(Origin {
        x: -f64::from(width) * level.units_per_cell / 2.0,
        z: -f64::from(height) * level.units_per_cell / 2.0,
    });
    Ok(())
}

/// The generated module, the palette legend, the report and, for a PNG height
/// map, the image to copy beside the module.
type Baked = (String, String, String, Option<PathBuf>);

fn bake(source: &[u8], root: &Path, inputs: &[PathBuf]) -> Result<Baked, String> {
    let mut level: Level = serde_json::from_slice(source).map_err(|e| e.to_string())?;
    if level.version != 1 {
        return Err(format!("unsupported level version {}", level.version));
    }
    let described = level
        .height_map
        .as_ref()
        .map(|map| (map.source.clone(), map.min, map.max));
    let corners = paint::heights(&mut level, root, inputs)?;
    resolve_grid(&mut level, corners)?;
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
    if let Some((source, min, max)) = &described {
        let (kind, rows) = match &level.height_image {
            Some(image) => (format!("{}-bit PNG", image.bits), &image.rows),
            None => ("PGM".into(), level.corner_heights.as_ref().unwrap()),
        };
        let (low, high) = rows
            .iter()
            .flatten()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &y| {
                (low.min(y), high.max(y))
            });
        writeln!(
            report,
            "heightMap: {source}, {kind} ({min} to {max}), corners from {low:.2} to {high:.2}"
        )
        .unwrap();
    }
    let ldtk = level.ldtk.take();
    if let Some(source) = &ldtk {
        source.describe(&mut report);
        source.validate_owners(&level)?;
    }
    let legend = paint::read(&mut level, root, inputs)?;
    let fields = ldtk.as_ref().map(ldtk::Source::placement_fields);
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
    let mut module = String::from(
        "type Placement = { id: string, x: number, z: number, headingDegrees: number?, points: { { x: number, z: number } }?",
    );
    if let Some(fields) = fields {
        module.push_str(&fields);
    }
    module.push_str(
        " }\ntype Placements = { Placement }\nlocal groups: { [string]: Placements? } = {\n",
    );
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
            if !marker.refs.is_empty() {
                module.push_str(", refs = {");
                for (name, target) in &marker.refs {
                    write!(module, "[\"{name}\"] = \"{target}\",").unwrap();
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
    module.push_str("}\nlocal heights: { number } = {\n");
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
    match &level.height_image {
        Some(image) => writeln!(
            module,
            "-- The height image sits beside this module, in the folder of the name\n-- `require` gave it.\nlocal here = (string.gsub(string.gsub(tostring((...)), \"%.[^.]*$\", \"\"), \"%.\", \"/\"))\nlocal heightMap = {{ image = here .. \"/height.png\", low = {}, high = {} }}",
            image.min, image.max
        )
        .unwrap(),
        None => module.push_str("local heightMap = nil\n"),
    }
    writeln!(
        module,
        "local originX, originZ, spacing = {}, {}, {}",
        level.origin.x, level.origin.z, level.units_per_cell
    )
    .unwrap();
    if !level.paths.is_empty() {
        module.push_str("type Segment = { x: number, z: number, dx: number, dz: number, start: number, stop: number }\n");
        module.push_str("type Segments = { Segment }\n");
        module.push_str(include_str!("level_path.tua"));
        module.push_str("local paths: { [string]: typeof(makePath({}))? } = {\n");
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
        module.push_str(
            "}\nlocal function path(_, name: string)
  local result = paths[name]
  if result == nil then
    error(\"unknown level path: \" .. name)
  end
  return result
end\n",
        );
    } else {
        module.push_str("local function path(_, name: string)\n  error(\"unknown level path: \" .. name)\nend\n");
    }
    module.push_str(include_str!("level_loader.tua"));
    let image = level.height_image.map(|image| image.path);
    Ok((module, legend, report, image))
}

pub(super) fn execute(
    cwd: &Path,
    pipeline: &AssetPipelineConfig,
    inputs: &[PathBuf],
    output: &Path,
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
    let (module, legend, report, image) =
        bake(&source, input.parent().unwrap(), inputs).map_err(fail)?;
    fs::write(output.join("level-info.txt"), report).map_err(|e| fail(e.to_string()))?;
    let mut outputs = vec!["level.tua".into(), "level-info.txt".into()];
    if let Some(image) = image {
        fs::copy(&image, output.join("height.png")).map_err(|e| fail(e.to_string()))?;
        outputs.push("height.png".into());
    }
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
            )
            .unwrap_err();
            assert!(err.contains(message), "{err}");
        }
    }

    /// Write a grayscale PNG of `columns` pixels per row.
    fn gray_png(path: &std::path::Path, columns: u32, depth: png::BitDepth, samples: &[u16]) {
        let rows = samples.len() as u32 / columns;
        let mut encoder = png::Encoder::new(std::fs::File::create(path).unwrap(), columns, rows);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(depth);
        let bytes: Vec<u8> = match depth {
            png::BitDepth::Sixteen => samples.iter().flat_map(|v| v.to_be_bytes()).collect(),
            _ => samples.iter().map(|&v| v as u8).collect(),
        };
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&bytes)
            .unwrap();
    }

    #[test]
    fn a_png_height_map_sets_the_grid_and_stays_an_image() {
        let root = std::env::temp_dir().join(format!("tua-level-png-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let deep = root.join("deep.png");
        let flat = root.join("flat.png");
        gray_png(
            &deep,
            3,
            png::BitDepth::Sixteen,
            &[0, 65535, 0, 13107, 0, 0],
        );
        gray_png(&flat, 3, png::BitDepth::Eight, &[0, 255, 51, 0, 0, 0]);
        let inputs = [deep.clone(), flat.clone()];
        let manifest = |extra: serde_json::Value| {
            let mut source = json!({
                "version": 1, "unitsPerCell": 2,
                "heightMap": {"source": "deep.png", "min": -1, "max": 9}
            });
            for (key, value) in extra.as_object().unwrap() {
                source[key] = value.clone();
            }
            serde_json::to_vec(&source).unwrap()
        };

        // Three by two pixels are corners of a two by one grid, centered on
        // the world origin. The heights stay in the image.
        let (module, _, report, image) = bake(&manifest(json!({})), &root, &inputs).unwrap();
        assert_eq!(image.as_deref(), Some(deep.as_path()));
        assert!(module.contains("local width, height = 2, 1"), "{module}");
        assert!(
            module.contains("local originX, originZ, spacing = -2, -1, 2"),
            "{module}"
        );
        assert!(
            module.contains(
                "local heightMap = { image = here .. \"/height.png\", low = -1, high = 9 }"
            ),
            "{module}"
        );
        assert!(
            module.contains("local heights: { number } = {\n}"),
            "{module}"
        );
        assert!(
            report
                .contains("heightMap: deep.png, 16-bit PNG (-1 to 9), corners from -1.00 to 9.00"),
            "{report}"
        );

        // An 8-bit map scales its red channel by 255, and an origin and a
        // matching size in the manifest are kept.
        let (_, _, report, _) = bake(
            &manifest(json!({
                "width": 2, "height": 1, "origin": {"x": 4, "z": 5},
                "heightMap": {"source": "flat.png", "min": 0, "max": 10}
            })),
            &root,
            &inputs,
        )
        .unwrap();
        assert!(
            report.contains("8-bit PNG (0 to 10), corners from 0.00 to 10.00"),
            "{report}"
        );
        assert!(report.contains("origin (4, 5)"), "{report}");

        for (extra, message) in [
            (
                json!({"width": 3}),
                "heightMap has 3 x 2 pixels, one per grid corner, which makes 2 x 1 cells: set width 2 and height 1, or leave both out",
            ),
            (
                json!({"heightMap": null, "width": 2}),
                "width and height are required without a heightMap",
            ),
            (
                json!({"heightMap": {"source": "missing.png", "min": 0, "max": 1}}),
                "declare \"missing.png\" in pipeline inputs",
            ),
        ] {
            let err = bake(&manifest(extra), &root, &inputs).unwrap_err();
            assert!(err.contains(message), "{err}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }
}
