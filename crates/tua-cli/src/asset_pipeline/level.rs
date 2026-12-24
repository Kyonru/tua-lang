//! Bake the shared, renderer-independent coordinate representation for authored levels.
#[path = "level_ground.rs"]
mod ground;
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
    /// The ground's colors, for the game and the preview.
    ground: Option<ground::Style>,
    /// The height of still water, for the game and the preview.
    water: Option<f64>,
    preview: Option<ground::Preview>,
    /// The selected LDtk level's size in pixels.
    #[serde(skip)]
    ldtk_pixels: Option<[u32; 2]>,
}

/// A file the bake writes beside the generated module.
#[derive(Debug)]
enum Extra {
    Copy(PathBuf),
    Bytes(Vec<u8>),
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

/// A key as a table field: bare when it is a Lua name, else quoted.
fn field_name(key: &str) -> String {
    // Lua 5.1's reserved words, and LuaJIT's `goto`.
    const RESERVED: [&str; 22] = [
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if",
        "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
    ];
    let mut chars = key.chars();
    let name = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !RESERVED.contains(&key);
    if name {
        key.to_owned()
    } else {
        format!("[\"{key}\"]")
    }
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

/// The generated module, the palette legend, the report, and the files to
/// write beside the module by name.
type Baked = (String, String, String, Vec<(&'static str, Extra)>);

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
    // Every key the manifest maps to, so a prefab with nothing placed yet
    // still has its field in `placed`.
    let mut declared: BTreeSet<String> = [&level.props, &level.cover]
        .into_iter()
        .flatten()
        .flat_map(paint::Layer::prefabs)
        .chain(ldtk.iter().flat_map(ldtk::Source::prefabs))
        .map(str::to_owned)
        .collect();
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

    if level.water.is_some_and(|water| !water.is_finite()) {
        return Err("water must be a finite height".into());
    }
    let style = level
        .ground
        .take()
        .map(|style| style.check(root, inputs))
        .transpose()?;
    let mut extras = Vec::new();
    if let Some(image) = &level.height_image {
        extras.push(("height.png", Extra::Copy(image.path.clone())));
    }
    if let Some(path) = style.as_ref().and_then(|s| s.paint_path()) {
        extras.push(("ground.png", Extra::Copy(path.to_path_buf())));
        writeln!(
            report,
            "ground paint: {}",
            path.file_name().unwrap().to_string_lossy()
        )
        .unwrap();
    }
    if let Some(preview) = level.preview.take() {
        let per_cell =
            ground::pixels_per_cell(&preview, [level.width, level.height], level.ldtk_pixels)?;
        let flat;
        let rows = match (&level.height_image, &level.corner_heights) {
            (Some(image), _) => &image.rows,
            (None, Some(rows)) => rows,
            (None, None) => {
                flat = vec![vec![0.0; level.width as usize + 1]; level.height as usize + 1];
                &flat
            }
        };
        let plain;
        let drawn = match &style {
            Some(style) => style,
            None => {
                plain = ground::Checked::plain(level.water.unwrap_or(0.0));
                &plain
            }
        };
        let grid = ground::Grid {
            cells: [level.width as usize, level.height as usize],
            origin: [level.origin.x, level.origin.z],
            spacing: level.units_per_cell,
            rows,
        };
        let image = ground::preview(drawn, &grid, level.water, per_cell)?;
        writeln!(
            report,
            "preview: {} x {} pixels, {per_cell} per cell",
            level.width as usize * per_cell,
            level.height as usize * per_cell
        )
        .unwrap();
        extras.push(("preview.png", Extra::Bytes(image)));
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
    declared.extend(groups.keys().map(|key| (*key).to_owned()));
    for prefab in &declared {
        groups.entry(prefab).or_default();
    }
    let mut module = String::from(
        "export type Placement = { id: string, x: number, z: number, headingDegrees: number?, points: { { x: number, z: number } }?",
    );
    if let Some(fields) = fields {
        module.push_str(&fields);
    }
    module.push_str(
        " }\nexport type Placements = { Placement }\nlocal groups: { [string]: Placements? } = {\n",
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
    // `placed` has one field per prefab key, so a misspelled key fails to
    // type-check and the editor completes the keys. It reads through to
    // `groups` instead of holding the arrays: a hot reload keeps the data
    // already in a module's tables and replaces its functions, so a function
    // serves the new placements.
    module.push_str("}\nlocal placed: {");
    for (index, prefab) in declared.iter().enumerate() {
        let separator = if index == 0 { " " } else { ", " };
        write!(module, "{separator}{}: Placements", field_name(prefab)).unwrap();
    }
    module.push_str(if declared.is_empty() { "}" } else { " }" });
    module.push_str(
        " = setmetatable({}, {\n  __index = function(_, prefab: string)\n    return groups[prefab]\n  end,\n}) :: any\nlocal heights: { number } = {\n",
    );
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
    if extras
        .iter()
        .any(|(_, extra)| matches!(extra, Extra::Copy(_)))
    {
        module.push_str("-- Images sit beside this module, in the folder of the name `require`\n-- gave it.\nlocal here = (string.gsub(string.gsub(tostring((...)), \"%.[^.]*$\", \"\"), \"%.\", \"/\"))\n");
    }
    match &level.height_image {
        Some(image) => writeln!(
            module,
            "local heightMap = {{ image = here .. \"/height.png\", low = {}, high = {} }}",
            image.min, image.max
        )
        .unwrap(),
        None => module.push_str("local heightMap = nil\n"),
    }
    match &style {
        Some(style) => style.write_module(&mut module),
        None => module.push_str("local ground = nil\n"),
    }
    match level.water {
        Some(water) => writeln!(module, "local water = {water}").unwrap(),
        None => module.push_str("local water = nil\n"),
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
    Ok((module, legend, report, extras))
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
    let (module, legend, report, extras) =
        bake(&source, input.parent().unwrap(), inputs).map_err(fail)?;
    fs::write(output.join("level-info.txt"), report).map_err(|e| fail(e.to_string()))?;
    let mut outputs = vec!["level.tua".into(), "level-info.txt".into()];
    for (name, extra) in extras {
        let written = match extra {
            Extra::Copy(path) => fs::copy(&path, output.join(name)).map(|_| ()),
            Extra::Bytes(bytes) => fs::write(output.join(name), bytes),
        };
        written.map_err(|e| fail(e.to_string()))?;
        outputs.push(name.into());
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

    #[test]
    fn each_prefab_key_is_a_field_of_placed() {
        let markers: Vec<_> = ["tree", "sea-glass", "end", "2d", "tree"]
            .iter()
            .enumerate()
            .map(|(i, prefab)| json!({"id": format!("m{i}"), "prefab": prefab, "column": i, "row": 0}))
            .collect();
        let source =
            json!({"version":1, "width":5, "height":1, "unitsPerCell":1, "markers": markers});
        let (module, _, _, _) = bake(
            &serde_json::to_vec(&source).unwrap(),
            std::path::Path::new("."),
            &[],
        )
        .unwrap();
        assert!(
            module.contains(r#"local placed: { ["2d"]: Placements, ["end"]: Placements, ["sea-glass"]: Placements, tree: Placements } = setmetatable"#),
            "{module}"
        );
        assert!(module.contains("  [\"tree\"] = {\n") && module.contains("__index = function"));
        let source = json!({"version":1, "width":1, "height":1, "unitsPerCell":1});
        let (module, _, _, _) = bake(
            &serde_json::to_vec(&source).unwrap(),
            std::path::Path::new("."),
            &[],
        )
        .unwrap();
        assert!(
            module.contains("local placed: {} = setmetatable"),
            "{module}"
        );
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
        let (module, _, report, extras) = bake(&manifest(json!({})), &root, &inputs).unwrap();
        assert!(
            matches!(extras.as_slice(), [("height.png", super::Extra::Copy(path))] if *path == deep),
            "{extras:?}"
        );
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
                json!({"heightMap": {"source": "flat.png", "min": -2, "max": -2}}),
                "PNG heightMap.max (-2) must be greater than heightMap.min (-2)",
            ),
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
