//! `tua level new`: start a level for the level importer. It writes the
//! manifest, an LDtk project and, for terrain, a height map, a Terrain layer
//! to paint terraces on and a Ground layer to paint paths on, with its path
//! tiles, and adds the level pipeline to `tua.toml`. It never replaces a
//! file.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path};

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tua_core::config::pipeline_setup::{add_asset_pipeline, NewAssetPipeline};
use tua_core::{path_security::reject_symlink_path, CONFIG_FILE};

use crate::error::CliError;

/// LDtk's grid, in pixels per cell.
const GRID: u32 = 16;
/// The starter height map's grid corners: 32 × 32 cells.
const CORNERS: usize = 33;
/// The plain level's size in cells.
const PLAIN_CELLS: [u32; 2] = [32, 18];
/// The height map's black and white heights, in world units.
const LOW: f64 = -2.0;
const HIGH: f64 = 8.0;

const HEADING: &str = "Degrees clockwise from the map's right edge.";

pub(crate) fn new_level(cwd: &Path, name: &str, terrain: bool) -> Result<String, CliError> {
    check_name(name)?;
    let root = cwd.canonicalize().map_err(|error| {
        CliError::usage(format!("cannot locate the project directory: {error}"))
    })?;
    let config_path = root.join(CONFIG_FILE);
    if !config_path.is_file() {
        return Err(CliError::usage(format!(
            "{CONFIG_FILE} is missing; run `tua init` first"
        )));
    }
    let loaded = tua_core::load_config_from_dir(&root).map_err(CliError::from_config_error)?;
    let source = relative_source(&loaded.config.source)?;
    let generated = join(&source, "generated");
    let output = format!("{generated}/{name}");

    let manifest = format!("maps/{name}.json");
    let ldtk = format!("maps/{name}.ldtk");
    let height = format!("maps/{name}-height.png");
    let path_tiles = format!("maps/{name}-path.png");
    let mut files: Vec<(String, Vec<u8>)> =
        vec![(manifest.clone(), manifest_text(name, terrain).into_bytes())];
    if terrain {
        files.push((height.clone(), height_map()?));
        files.push((path_tiles.clone(), path_tileset()?));
    }
    files.push((ldtk.clone(), ldtk_project(name, terrain, &output)?));
    for (path, _) in &files {
        let target = root.join(path);
        reject_symlink_path(&root, &target).map_err(CliError::usage)?;
        if target.exists() {
            return Err(CliError::usage(format!(
                "{path} already exists; choose another level name or move it"
            )));
        }
    }

    let mut inputs = vec![manifest.as_str(), ldtk.as_str()];
    if terrain {
        inputs.push(height.as_str());
        inputs.push(path_tiles.as_str());
    }
    let original_config =
        fs::read_to_string(&config_path).map_err(|error| io_error(&config_path, error))?;
    let config_text = add_asset_pipeline(
        &original_config,
        &NewAssetPipeline {
            name,
            builtin: "level",
            inputs: &inputs,
            output: &output,
        },
    )
    .map_err(CliError::usage)?;

    let ignore_path = root.join(".gitignore");
    reject_symlink_path(&root, &ignore_path).map_err(CliError::usage)?;
    let original_ignore = match fs::read_to_string(&ignore_path) {
        Ok(contents) => Some(contents),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(io_error(&ignore_path, error)),
    };
    let ignored = format!("/{generated}/");
    let addition = tua_core::config::gitignore_addition(
        original_ignore.as_deref().unwrap_or_default(),
        &[&ignored],
    );

    publish(
        &root,
        &files,
        &original_config,
        &config_text,
        original_ignore,
        &addition,
    )?;

    let mut lines: Vec<String> = files
        .iter()
        .map(|(path, _)| format!("created {path}"))
        .collect();
    lines.push(format!(
        "added the `{name}` level pipeline to {CONFIG_FILE}"
    ));
    if !addition.is_empty() {
        lines.push(format!("added {ignored} to .gitignore"));
    }
    lines.push(String::new());
    lines.push("Next:".to_owned());
    lines.push(format!(
        "  Run `tua build` to bake the level into {output}."
    ));
    if terrain {
        lines.push(format!(
            "  Open {ldtk} in LDtk to place objects over the island's preview, then save."
        ));
        lines.push(format!(
            "  Paint {height} in an image editor to reshape the island."
        ));
        lines.push(
            "  Paint Ramp or Wall cells on its Terrain layer to step the ground into terraces."
                .to_owned(),
        );
        lines.push(format!(
            "  Paint Path cells on its Ground layer, and LDtk lays tiles from {path_tiles}."
        ));
    } else {
        lines.push(format!(
            "  Open {ldtk} in LDtk to place objects, then save."
        ));
    }
    let binding = if tua_core::is_valid_rename_identifier(name) {
        name
    } else {
        "level"
    };
    lines.push(format!(
        "  Read it in a game with `local {binding} = require(\"generated.{name}.level\")`."
    ));
    Ok(lines.join("\n"))
}

// Only newly created map files belong to this operation. Publish the config
// and ignore edits atomically per file, restoring the config on a late error.
fn publish(
    root: &Path,
    files: &[(String, Vec<u8>)],
    original_config: &str,
    config_text: &str,
    original_ignore: Option<String>,
    addition: &str,
) -> Result<(), CliError> {
    let config_path = root.join(CONFIG_FILE);
    let ignore_path = root.join(".gitignore");
    let maps = root.join("maps");
    let new_directory = !maps.exists();
    fs::create_dir_all(&maps).map_err(|error| io_error(&maps, error))?;
    let mut written = Vec::new();
    let mut config_written = false;
    let result = (|| {
        for (path, bytes) in files {
            let target = root.join(path);
            create(&target, bytes)?;
            written.push(target);
        }
        crate::atomic_fs::write(&config_path, config_text)
            .map_err(|error| io_error(&config_path, error))?;
        config_written = true;
        if addition.is_empty() {
            return Ok(());
        }
        match original_ignore {
            Some(mut contents) => {
                contents.push_str(addition);
                crate::atomic_fs::write(&ignore_path, contents)
                    .map_err(|error| io_error(&ignore_path, error))
            }
            None => create(&ignore_path, addition.as_bytes()),
        }
    })();

    if let Err(error) = &result {
        if config_written {
            // Keep the inputs if their pipeline could not be removed.
            crate::atomic_fs::write(&config_path, original_config).map_err(|restore| {
                CliError::usage(format!(
                    "{}. Could not restore {CONFIG_FILE}: {restore}. Kept the level files.",
                    error.message
                ))
            })?;
        }
        for path in written {
            let _ = fs::remove_file(path);
        }
        if new_directory {
            let _ = fs::remove_dir(maps);
        }
    }
    result
}

fn check_name(name: &str) -> Result<(), CliError> {
    let mut chars = name.chars();
    let valid = chars.next().is_some_and(|first| first.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && name.len() <= 40;
    if valid {
        Ok(())
    } else {
        Err(CliError::usage(format!(
            "`{name}` cannot name a level: use up to 40 lowercase letters, digits and underscores, starting with a letter, such as `island` or `cave_2`"
        )))
    }
}

/// The source folder as a forward-slash path inside the project, or empty
/// for the project root.
fn relative_source(source: &Path) -> Result<String, CliError> {
    let mut parts = Vec::new();
    for component in source.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
            Component::CurDir => {}
            _ => {
                return Err(CliError::usage(format!(
                    "the project's source folder `{}` must be inside the project",
                    source.display()
                )))
            }
        }
    }
    Ok(parts.join("/"))
}

fn join(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}

/// The level's LDtk identifier: the name with a capital first letter.
fn level_identifier(name: &str) -> String {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => String::new(),
    }
}

fn manifest_text(name: &str, terrain: bool) -> String {
    let level = level_identifier(name);
    let shape = if terrain {
        format!(
            r##"  "unitsPerCell": 1,
  "heightMap": {{ "source": "{name}-height.png", "min": {LOW}, "max": {HIGH} }},
  "water": 0,
  "ground": {{
    "bands": [
      {{ "top": 0.05, "color": "#D1BD94" }},
      {{ "top": 0.6, "color": "#F2DBA3" }},
      {{ "top": 4.5, "color": "#8FC966", "cliff": "#B8A8A3", "speckle": {{ "color": "#73B35C", "share": 0.35 }} }},
      {{ "top": 6.2, "color": "#7DB35C", "cliff": "#94858F" }},
      {{ "color": "#B8A8A3" }}
    ],
    "cliffAngle": 52
  }},
  "terrace": {{ "step": 1, "hardness": 0.6, "base": 0.6 }},
  "preview": {{}},
"##
        )
    } else {
        format!(
            r#"  "width": {},
  "height": {},
  "origin": {{ "x": 0, "z": 0 }},
  "unitsPerCell": {GRID},
"#,
            PLAIN_CELLS[0], PLAIN_CELLS[1]
        )
    };
    // Unpainted ground keeps its painted slope; Ramp cells take the
    // terrace's own hardness, and Wall cells stand as vertical walls. The
    // Ground layer's tiles paint the ground's texture.
    let terrace = if terrain {
        r#",
    "terrace": {
      "layer": "Terrain",
      "values": { "0": "slope", "1": "slope", "2": "ramp", "3": "wall" }
    },
    "paint": { "layers": ["Ground"] }"#
    } else {
        ""
    };
    format!(
        r#"{{
  "version": 1,
{shape}  "ldtk": {{
    "source": "{name}.ldtk",
    "level": "{level}",
    "entities": {{
      "layer": "Objects",
      "prefabs": {{
        "Start": {{ "prefab": "start", "heading": "Heading" }},
        "Tree": {{ "prefab": "tree", "numbers": ["Size"] }},
        "Rock": {{ "prefab": "rock", "numbers": ["Size"] }}
      }}
    }}{terrace}
  }}
}}
"#
    )
}

/// The starter island's height at `u`, `v`, each from -1 to 1 across the
/// map: a beach ring, grassland and a hill a little north-east of the
/// middle, with the seabed sloping to `LOW`.
fn starter_height(u: f64, v: f64) -> f64 {
    let angle = v.atan2(u);
    let reach = 0.70 + 0.07 * (3.0 * angle + 0.4).sin() + 0.04 * (5.0 * angle + 1.3).sin();
    let inland = 1.0 - u.hypot(v) / reach;
    if inland < 0.0 {
        return (-2.0 * (-inland * 2.5).min(1.0)).max(LOW);
    }
    let rise = if inland < 1.0 {
        inland * inland * (3.0 - 2.0 * inland)
    } else {
        1.0
    };
    let slope = ((inland - 0.12) / 0.5).clamp(0.0, 1.0);
    let land = 0.5 * (inland / 0.14).min(1.0) + 2.9 * slope * slope * (3.0 - 2.0 * slope);
    let hill = 4.4 * (-((u - 0.18).powi(2) + (v + 0.12).powi(2)) / 0.07).exp();
    (land + hill * rise).min(HIGH)
}

/// A 16-bit grayscale PNG, one pixel per grid corner, black at `LOW` and
/// white at `HIGH`.
fn height_map() -> Result<Vec<u8>, CliError> {
    let mut samples = Vec::with_capacity(CORNERS * CORNERS * 2);
    let last = (CORNERS - 1) as f64;
    for z in 0..CORNERS {
        for x in 0..CORNERS {
            let height = starter_height(2.0 * x as f64 / last - 1.0, 2.0 * z as f64 / last - 1.0);
            let level = ((height - LOW) / (HIGH - LOW) * 65535.0).round() as u16;
            samples.extend_from_slice(&level.to_be_bytes());
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, CORNERS as u32, CORNERS as u32);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Sixteen);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&samples))
        .map_err(|error| CliError::usage(format!("cannot encode the height map: {error}")))?;
    Ok(bytes)
}

/// The path tiles' shapes. Each is open on the side LDtk's rules flip it
/// toward: above, on the left, above and on the left with a rounded corner,
/// or only at the upper-left diagonal.
#[derive(Clone, Copy)]
enum PathTile {
    Plain,
    Top,
    Left,
    Outer,
    Inner,
}

/// The path tileset: 16-pixel tiles in a 4 × 3 sheet, in sand colors with a
/// darker rim, soft blotches and a few pebbles. Row 0 holds four plain
/// tiles, row 1 two tiles open above and two open on the left, and row 2
/// two outer and two inner corners, so each rule picks one of two or four.
fn path_tileset() -> Result<Vec<u8>, CliError> {
    const TILES: [(PathTile, u64); 12] = [
        (PathTile::Plain, 1),
        (PathTile::Plain, 2),
        (PathTile::Plain, 3),
        (PathTile::Plain, 4),
        (PathTile::Top, 5),
        (PathTile::Top, 9),
        (PathTile::Left, 6),
        (PathTile::Left, 10),
        (PathTile::Outer, 7),
        (PathTile::Outer, 11),
        (PathTile::Inner, 8),
        (PathTile::Inner, 12),
    ];
    const RIM: [u8; 3] = [0xB8, 0x9A, 0x6A];
    const SAND: [u8; 3] = [0xD9, 0xBF, 0x8C];
    const LIGHT: [u8; 3] = [0xDF, 0xC7, 0x96];
    const DARK: [u8; 3] = [0xD1, 0xB5, 0x82];
    const PEBBLE: [u8; 3] = [0x9C, 0x92, 0x88];
    // How far the path's edge sits in from an open side, and the radius of
    // an outer corner.
    const MARGIN: f64 = 3.0;
    const RADIUS: f64 = 7.0;
    let noise = |x: u64, y: u64, salt: u64| {
        let h = ((x * 73856093) ^ (y * 19349663) ^ (salt * 83492791)) & 0xFFFF_FFFF;
        let h = (h * 2654435761) & 0xFFFF_FFFF;
        (h >> 8) as f64 / f64::from(1u32 << 24)
    };
    // A one-pixel swell in the middle of each open side, so straight edges
    // are not ruled lines; it is flat where tiles meet.
    let bump = |t: f64| if (6.0..=9.0).contains(&t) { 1.0 } else { 0.0 };
    // How far a pixel's center lies inside the path; negative is outside.
    let inside = |kind: PathTile, x: f64, y: f64| {
        let (px, py) = (x + 0.5, y + 0.5);
        match kind {
            PathTile::Plain => f64::INFINITY,
            PathTile::Top => py - MARGIN - bump(x),
            PathTile::Left => px - MARGIN - bump(y),
            PathTile::Outer => {
                let center = MARGIN + RADIUS;
                if px < center && py < center {
                    RADIUS - (px - center).hypot(py - center)
                } else {
                    let top = py - MARGIN - if px >= center { bump(x) } else { 0.0 };
                    let left = px - MARGIN - if py >= center { bump(y) } else { 0.0 };
                    top.min(left)
                }
            }
            PathTile::Inner => px.hypot(py) - MARGIN,
        }
    };
    let size = GRID as usize;
    let (columns, rows) = (4, 3);
    let width = columns * size;
    let mut pixels = vec![0u8; width * rows * size * 4];
    for (index, &(kind, salt)) in TILES.iter().enumerate() {
        let (left, top) = (index % columns * size, index / columns * size);
        let pebbles = if matches!(kind, PathTile::Plain) {
            0.035
        } else {
            0.022
        };
        for y in 0..size {
            for x in 0..size {
                let depth = inside(kind, x as f64, y as f64);
                if depth < 0.0 {
                    continue;
                }
                let (cx, cy) = (x as u64, y as u64);
                let color = if depth < 1.0 {
                    RIM
                } else if depth >= 2.0 && noise(cx, cy, salt + 101) < pebbles {
                    PEBBLE
                } else {
                    match noise(cx / 2, cy / 2, salt) {
                        b if b < 0.16 => LIGHT,
                        b if b > 0.86 => DARK,
                        _ => SAND,
                    }
                };
                let at = ((top + y) * width + left + x) * 4;
                pixels[at..at + 4].copy_from_slice(&[color[0], color[1], color[2], 255]);
            }
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, (rows * size) as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&pixels))
        .map_err(|error| CliError::usage(format!("cannot encode the path tiles: {error}")))?;
    Ok(bytes)
}

struct Uids(u32);

impl Uids {
    fn next(&mut self) -> u32 {
        self.0 += 1;
        self.0
    }
}

/// A stable LDtk instance id for one part of the named level.
fn iid(name: &str, part: &str) -> String {
    let digest = Sha256::digest(format!("tua level {name} {part}").as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn float_field(
    uids: &mut Uids,
    name: &str,
    doc: &str,
    default: f64,
    minimum: Option<f64>,
) -> Value {
    json!({
        "identifier": name, "doc": doc, "__type": "Float", "uid": uids.next(), "type": "F_Float",
        "isArray": false, "canBeNull": false, "arrayMinLength": null, "arrayMaxLength": null,
        "editorDisplayMode": "NameAndValue", "editorDisplayScale": 1, "editorDisplayPos": "Above",
        "editorLinkStyle": "CurvedArrow", "editorDisplayColor": null, "editorAlwaysShow": false,
        "editorShowInWorld": true, "editorCutLongValues": true, "editorTextSuffix": null,
        "editorTextPrefix": null, "useForSmartColor": false, "exportToToc": false,
        "searchable": false, "min": minimum, "max": null, "regex": null, "acceptFileTypes": null,
        "defaultOverride": { "id": "V_Float", "params": [default] }, "textLanguageMode": null,
        "symmetricalRef": false, "autoChainRef": false, "allowOutOfLevelRef": false,
        "allowedRefs": "OnlySame", "allowedRefsEntityUid": null, "allowedRefTags": [],
        "tilesetUid": null,
    })
}

fn entity_def(
    uids: &mut Uids,
    name: &str,
    color: &str,
    doc: &str,
    max_count: u32,
    field: Value,
) -> Value {
    json!({
        "identifier": name, "uid": uids.next(), "tags": [], "exportToToc": false,
        "allowOutOfBounds": false, "doc": doc, "width": GRID, "height": GRID,
        "resizableX": false, "resizableY": false, "minWidth": null, "maxWidth": null,
        "minHeight": null, "maxHeight": null, "keepAspectRatio": false, "tileOpacity": 1,
        "fillOpacity": 0.4, "lineOpacity": 1, "hollow": false, "color": color,
        "renderMode": "Ellipse", "showName": true, "tilesetId": null,
        "tileRenderMode": "FitInside", "tileRect": null, "uiTileRect": null,
        "nineSliceBorders": [], "maxCount": max_count, "limitScope": "PerLevel",
        "limitBehavior": "MoveLastOne", "pivotX": 0.5, "pivotY": 0.5, "fieldDefs": [field],
    })
}

/// An LDtk 1.5.3 project with one level, an Objects layer holding Start,
/// Tree and Rock, and a few starter objects. A terrain level shows the
/// importer's preview as its background, under a Terrain layer for painting
/// terraces.
fn ldtk_project(name: &str, terrain: bool, output: &str) -> Result<Vec<u8>, CliError> {
    let mut uids = Uids(0);
    let layer_uid = uids.next();
    let start_field = float_field(
        &mut uids,
        "Heading",
        &format!("Facing. {HEADING}"),
        0.0,
        None,
    );
    let start = entity_def(
        &mut uids,
        "Start",
        "#FAD1A8",
        "Where the player starts.",
        1,
        start_field,
    );
    let tree_field = float_field(
        &mut uids,
        "Size",
        "A scale for the game: 1 is its usual size.",
        1.0,
        Some(0.1),
    );
    let tree = entity_def(&mut uids, "Tree", "#3D8566", "A tree.", 0, tree_field);
    let rock_field = float_field(
        &mut uids,
        "Size",
        "A scale for the game: 1 is its usual size.",
        1.0,
        Some(0.1),
    );
    let rock = entity_def(&mut uids, "Rock", "#B8A8A3", "A rock.", 0, rock_field);
    // Only a terrain level has the Terrain layer, so a plain level keeps its ids.
    let terrain_uid = if terrain { uids.next() } else { 0 };
    let level_uid = uids.next();

    let cells = if terrain {
        [(CORNERS - 1) as u32; 2]
    } else {
        PLAIN_CELLS
    };
    // Each starter object, at the center of its cell.
    let placed: &[(&Value, &str, [u32; 2], f64)] = if terrain {
        &[
            (&start, "start", [16, 23], 270.0),
            (&tree, "tree:1", [11, 12], 1.0),
            (&tree, "tree:2", [20, 20], 0.8),
            (&tree, "tree:3", [10, 18], 1.2),
            (&tree, "tree:4", [22, 14], 0.9),
            (&rock, "rock:1", [13, 21], 1.0),
            (&rock, "rock:2", [21, 10], 0.7),
        ]
    } else {
        &[
            (&start, "start", [4, 9], 0.0),
            (&tree, "tree:1", [12, 4], 1.0),
            (&tree, "tree:2", [20, 13], 1.0),
            (&rock, "rock:1", [26, 6], 1.0),
        ]
    };
    let level_iid = iid(name, "level");
    let layer_iid = iid(name, "layer");
    let instances: Vec<Value> = placed
        .iter()
        .map(|(def, key, [column, row], value)| {
            let px = [column * GRID + GRID / 2, row * GRID + GRID / 2];
            let field = &def["fieldDefs"][0];
            json!({
                "__identifier": def["identifier"], "__grid": [column, row], "__pivot": [0.5, 0.5],
                "__tags": [], "__tile": null, "__smartColor": def["color"], "iid": iid(name, key),
                "width": GRID, "height": GRID, "defUid": def["uid"], "px": px,
                "fieldInstances": [{
                    "__identifier": field["identifier"], "__type": "Float", "__value": value,
                    "__tile": null, "defUid": field["uid"],
                    "realEditorValues": [{ "id": "V_Float", "params": [value] }],
                }],
                "__worldX": px[0], "__worldY": px[1],
            })
        })
        .collect();

    let width = cells[0] * GRID;
    let height = cells[1] * GRID;
    let (background, background_position, background_box) = if terrain {
        // The importer writes the preview into the generated folder, which
        // sits beside the maps folder's parent.
        (
            json!(format!("../{output}/preview.png")),
            json!("Unscaled"),
            json!({ "topLeftPx": [0, 0], "scale": [1, 1], "cropRect": [0, 0, width, height] }),
        )
    } else {
        (Value::Null, Value::Null, Value::Null)
    };
    let layer_def = json!({
        "__type": "Entities", "identifier": "Objects", "type": "Entities",
        "uid": layer_uid, "doc": "The level's objects.", "uiColor": null,
        "gridSize": GRID, "guideGridWid": 0, "guideGridHei": 0, "displayOpacity": 1,
        "inactiveOpacity": 0.6, "hideInList": false, "hideFieldsWhenInactive": true,
        "canSelectWhenInactive": true, "renderInWorldView": true, "pxOffsetX": 0,
        "pxOffsetY": 0, "parallaxFactorX": 0, "parallaxFactorY": 0,
        "parallaxScaling": true, "requiredTags": [], "excludedTags": [],
        "autoTilesKilledByOtherLayerUid": null, "uiFilterTags": [],
        "useAsyncRender": false, "intGridValues": [], "intGridValuesGroups": [],
        "autoRuleGroups": [], "autoSourceLayerDefUid": null, "tilesetDefUid": null,
        "tilePivotX": 0, "tilePivotY": 0, "biomeFieldUid": null,
    });
    let layer = json!({
        "__identifier": "Objects", "__type": "Entities", "__cWid": cells[0],
        "__cHei": cells[1], "__gridSize": GRID, "__opacity": 1,
        "__pxTotalOffsetX": 0, "__pxTotalOffsetY": 0, "__tilesetDefUid": null,
        "__tilesetRelPath": null, "iid": layer_iid, "levelId": level_uid,
        "layerDefUid": layer_uid, "pxOffsetX": 0, "pxOffsetY": 0, "visible": true,
        "optionalRules": [], "intGridCsv": [], "autoLayerTiles": [], "seed": 4242,
        "overrideTilesetUid": null, "gridTiles": [], "entityInstances": instances,
    });
    let mut layer_defs = vec![layer_def];
    let mut layers = vec![layer];
    let mut tilesets = Vec::new();
    if terrain {
        let (def, instance) = terrain_layer(name, terrain_uid, level_uid, cells);
        layer_defs.push(def);
        layers.push(instance);
        let (tileset, def, instance) = ground_layer(name, &mut uids, level_uid, cells);
        tilesets.push(tileset);
        layer_defs.push(def);
        layers.push(instance);
    }
    let level = json!({
        "identifier": level_identifier(name), "iid": level_iid, "uid": level_uid,
        "worldX": 0, "worldY": 0, "worldDepth": 0, "pxWid": width, "pxHei": height,
        "__bgColor": "#2F6F9F", "bgColor": null, "useAutoIdentifier": false,
        "bgRelPath": background, "bgPos": background_position, "bgPivotX": 0.5,
        "bgPivotY": 0.5, "__smartColor": "#97B7CF", "__bgPos": background_box,
        "externalRelPath": null, "fieldInstances": [], "layerInstances": layers,
        "__neighbours": [],
    });
    let header = json!({
        "fileType": "LDtk Project JSON", "app": "LDtk", "doc": "https://ldtk.io/json",
        "schema": "https://ldtk.io/files/JSON_SCHEMA.json",
        "appAuthor": "Sebastien 'deepnight' Benard", "appVersion": "1.5.3",
        "url": "https://ldtk.io",
    });
    let mut project = json!({
        "__header__": header, "iid": iid(name, "project"), "jsonVersion": "1.5.3",
        "appBuildId": 473703, "nextUid": uids.next(), "identifierStyle": "Capitalize",
        "toc": [], "worldLayout": "Free", "worldGridWidth": width, "worldGridHeight": height,
        "defaultLevelWidth": width, "defaultLevelHeight": height, "defaultPivotX": 0.5,
        "defaultPivotY": 0.5, "defaultGridSize": GRID, "defaultEntityWidth": GRID,
        "defaultEntityHeight": GRID, "bgColor": "#40465B", "defaultLevelBgColor": "#2F6F9F",
    });
    let settings = json!({
        "minifyJson": false, "externalLevels": false, "exportTiled": false,
        "simplifiedExport": false, "imageExportMode": "None", "exportLevelBg": true,
        "pngFilePattern": null, "backupOnSave": false, "backupLimit": 10,
        "backupRelPath": null, "levelNamePattern": "Level_%idx", "tutorialDesc": null,
        "customCommands": [], "flags": [],
        "defs": {
            "layers": layer_defs, "entities": [start, tree, rock], "tilesets": tilesets,
            "enums": [], "externalEnums": [], "levelFields": [],
        },
        "levels": [level], "worlds": [], "dummyWorldIid": iid(name, "world"),
    });
    if let (Value::Object(project), Value::Object(settings)) = (&mut project, settings) {
        project.extend(settings);
    }
    let mut text = serde_json::to_string_pretty(&project)
        .map_err(|error| CliError::usage(format!("cannot write the LDtk project: {error}")))?;
    text.push('\n');
    Ok(text.into_bytes())
}

/// The Terrain IntGrid layer's definition and its empty instance: paint
/// Slope, Ramp and Wall cells on it to shape the terraces. It sits under
/// the Objects layer and lets the preview show through.
fn terrain_layer(name: &str, uid: u32, level_uid: u32, cells: [u32; 2]) -> (Value, Value) {
    let value = |value: u32, identifier: &str, color: &str| json!({ "value": value, "identifier": identifier, "color": color, "tile": null, "groupUid": 0 });
    let def = json!({
        "__type": "IntGrid", "identifier": "Terrain", "type": "IntGrid", "uid": uid,
        "doc": "Where the ground steps into terraces: Slope keeps the painted slope, Ramp makes shelves joined by ramps, and Wall makes shelves joined by vertical walls.",
        "uiColor": null, "gridSize": GRID, "guideGridWid": 0, "guideGridHei": 0,
        "displayOpacity": 0.45, "inactiveOpacity": 0.3, "hideInList": false,
        "hideFieldsWhenInactive": true, "canSelectWhenInactive": true,
        "renderInWorldView": true, "pxOffsetX": 0, "pxOffsetY": 0, "parallaxFactorX": 0,
        "parallaxFactorY": 0, "parallaxScaling": true, "requiredTags": [], "excludedTags": [],
        "autoTilesKilledByOtherLayerUid": null, "uiFilterTags": [], "useAsyncRender": false,
        "intGridValues": [
            value(1, "Slope", "#6FBF73"),
            value(2, "Ramp", "#E8C15A"),
            value(3, "Wall", "#8E5E8F"),
        ],
        "intGridValuesGroups": [], "autoRuleGroups": [], "autoSourceLayerDefUid": null,
        "tilesetDefUid": null, "tilePivotX": 0, "tilePivotY": 0, "biomeFieldUid": null,
    });
    let instance = json!({
        "__identifier": "Terrain", "__type": "IntGrid", "__cWid": cells[0],
        "__cHei": cells[1], "__gridSize": GRID, "__opacity": 0.45,
        "__pxTotalOffsetX": 0, "__pxTotalOffsetY": 0, "__tilesetDefUid": null,
        "__tilesetRelPath": null, "iid": iid(name, "terrain"), "levelId": level_uid,
        "layerDefUid": uid, "pxOffsetX": 0, "pxOffsetY": 0, "visible": true,
        "optionalRules": [], "intGridCsv": vec![0; (cells[0] * cells[1]) as usize],
        "autoLayerTiles": [], "seed": 4243, "overrideTilesetUid": null, "gridTiles": [],
        "entityInstances": [],
    });
    (def, instance)
}

/// The path tileset's definition, and the Ground IntGrid layer's definition
/// and empty instance: paint Path cells on it, and its rules lay the path
/// tiles. Outer corners come first, then edges, inner corners and the
/// middle, and each rule stops at its first match, so every Path cell gets
/// one tile. The importer draws the tiles into the ground's texture.
fn ground_layer(
    name: &str,
    uids: &mut Uids,
    level_uid: u32,
    cells: [u32; 2],
) -> (Value, Value, Value) {
    let tileset_uid = uids.next();
    let tileset = json!({
        "__cWid": 4, "__cHei": 3, "identifier": "PathTiles", "uid": tileset_uid,
        "relPath": format!("{name}-path.png"), "embedAtlas": null, "pxWid": 4 * GRID,
        "pxHei": 3 * GRID, "tileGridSize": GRID, "spacing": 0, "padding": 0, "tags": [],
        "tagsSourceEnumUid": null, "enumTags": [], "customData": [], "savedSelections": [],
    });
    let uid = uids.next();
    let group_uid = uids.next();
    let mut rule = |pattern: [i32; 9], tiles: &[u32], flip_x: bool, flip_y: bool| {
        json!({
            "uid": uids.next(), "active": true, "size": 3,
            "tileRectsIds": tiles.iter().map(|&tile| [tile]).collect::<Vec<_>>(),
            "alpha": 1, "chance": 1, "breakOnMatch": true, "pattern": pattern,
            "flipX": flip_x, "flipY": flip_y, "xModulo": 1, "yModulo": 1, "xOffset": 0,
            "yOffset": 0, "tileXOffset": 0, "tileYOffset": 0, "tileRandomXMin": 0,
            "tileRandomXMax": 0, "tileRandomYMin": 0, "tileRandomYMax": 0,
            "checker": "None", "tileMode": "Single", "pivotX": 0, "pivotY": 0,
            "outOfBoundsValue": null, "invalidated": false, "perlinActive": false,
            "perlinSeed": 2950, "perlinScale": 0.2, "perlinOctaves": 2,
        })
    };
    // 1 is a Path cell, -1 any other, and 0 either, around the cell in the
    // middle.
    let rules = [
        rule([0, -1, 0, -1, 1, 0, 0, 0, 0], &[8, 9], true, true),
        rule([0, -1, 0, 0, 1, 0, 0, 0, 0], &[4, 5], false, true),
        rule([0, 0, 0, -1, 1, 0, 0, 0, 0], &[6, 7], true, false),
        rule([-1, 1, 0, 1, 1, 0, 0, 0, 0], &[10, 11], true, true),
        rule([0, 0, 0, 0, 1, 0, 0, 0, 0], &[0, 1, 2, 3], false, false),
    ];
    let def = json!({
        "__type": "IntGrid", "identifier": "Ground", "type": "IntGrid", "uid": uid,
        "doc": "The ground's texture: paint Path cells, and LDtk lays path tiles over them.",
        "uiColor": null, "gridSize": GRID, "guideGridWid": 0, "guideGridHei": 0,
        "displayOpacity": 1, "inactiveOpacity": 1, "hideInList": false,
        "hideFieldsWhenInactive": true, "canSelectWhenInactive": true,
        "renderInWorldView": true, "pxOffsetX": 0, "pxOffsetY": 0, "parallaxFactorX": 0,
        "parallaxFactorY": 0, "parallaxScaling": true, "requiredTags": [], "excludedTags": [],
        "autoTilesKilledByOtherLayerUid": null, "uiFilterTags": [], "useAsyncRender": false,
        "intGridValues": [{
            "value": 1, "identifier": "Path", "color": "#C9A66B", "groupUid": 0,
            "tile": { "tilesetUid": tileset_uid, "x": 0, "y": 0, "w": GRID, "h": GRID },
        }],
        "intGridValuesGroups": [],
        "autoRuleGroups": [{
            "uid": group_uid, "name": "Path", "color": null, "icon": null, "active": true,
            "isOptional": false, "rules": rules, "usesWizard": false,
            "requiredBiomeValues": [], "biomeRequirementMode": 0,
        }],
        "autoSourceLayerDefUid": null, "tilesetDefUid": tileset_uid, "tilePivotX": 0,
        "tilePivotY": 0, "biomeFieldUid": null,
    });
    let instance = json!({
        "__identifier": "Ground", "__type": "IntGrid", "__cWid": cells[0],
        "__cHei": cells[1], "__gridSize": GRID, "__opacity": 1,
        "__pxTotalOffsetX": 0, "__pxTotalOffsetY": 0, "__tilesetDefUid": tileset_uid,
        "__tilesetRelPath": format!("{name}-path.png"), "iid": iid(name, "ground"),
        "levelId": level_uid, "layerDefUid": uid, "pxOffsetX": 0, "pxOffsetY": 0,
        "visible": true, "optionalRules": [],
        "intGridCsv": vec![0; (cells[0] * cells[1]) as usize], "autoLayerTiles": [],
        "seed": 4244, "overrideTilesetUid": null, "gridTiles": [], "entityInstances": [],
    });
    (tileset, def, instance)
}

fn create(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| io_error(path, error))?;
    if let Err(error) = file.write_all(bytes) {
        let _ = fs::remove_file(path);
        return Err(io_error(path, error));
    }
    Ok(())
}

fn io_error(path: &Path, error: io::Error) -> CliError {
    CliError::usage(format!("cannot write {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{check_name, iid, path_tileset, starter_height, HIGH, LOW};

    #[test]
    fn a_late_ignore_failure_restores_the_config_and_removes_only_new_files() {
        use std::fs;
        let temp =
            crate::atomic_fs::DirectoryStage::new(&std::env::temp_dir().join("level-new")).unwrap();
        let root = temp.path();
        let config = "source = \"src\"\n";
        fs::write(root.join(super::CONFIG_FILE), config).unwrap();
        // A file appeared since preflight saw no ignore file.
        fs::write(root.join(".gitignore"), "user edits").unwrap();
        let files = [("maps/lake.json".to_string(), b"{}".to_vec())];
        let result = super::publish(root, &files, config, "updated", None, "/src/generated/\n");
        assert!(result.unwrap_err().message.contains(".gitignore"));
        assert_eq!(
            fs::read_to_string(root.join(super::CONFIG_FILE)).unwrap(),
            config
        );
        assert_eq!(
            fs::read_to_string(root.join(".gitignore")).unwrap(),
            "user edits"
        );
        assert!(!root.join("maps").exists());
    }

    #[test]
    fn level_names_suit_module_paths_and_ldtk() {
        assert!(check_name(&"a".repeat(40)).is_ok());
        assert!(check_name(&"a".repeat(41))
            .unwrap_err()
            .message
            .contains("40"));
        for good in ["island", "cave_2", "a"] {
            assert!(check_name(good).is_ok(), "{good}");
        }
        for bad in ["", "Island", "2cave", "my-island", "my island", "../x"] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_starter_island_has_sea_beach_and_a_hill() {
        assert_eq!(starter_height(-1.0, -1.0), LOW);
        assert!(starter_height(0.0, 0.0) > 3.0);
        let peak = starter_height(0.18, -0.12);
        assert!(peak > 6.0 && peak <= HIGH, "{peak}");
        assert_eq!(iid("island", "level"), iid("island", "level"));
        assert_ne!(iid("island", "level"), iid("cave", "level"));
        assert_eq!(iid("island", "level").len(), 36);
    }

    // Plain tiles cover their square. An edge or outer corner leaves its open
    // sides clear, and an inner corner only its upper-left corner.
    #[test]
    fn each_path_tile_is_open_where_its_rule_expects() {
        let bytes = path_tileset().unwrap();
        let mut reader = png::Decoder::new(bytes.as_slice()).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut pixels).unwrap();
        assert_eq!((reader.info().width, reader.info().height), (64, 48));
        let opaque = |tile: usize, x: usize, y: usize| {
            pixels[((tile / 4 * 16 + y) * 64 + tile % 4 * 16 + x) * 4 + 3] == 255
        };
        for tile in 0..4 {
            assert!((0..16).all(|y| (0..16).all(|x| opaque(tile, x, y))));
        }
        for tile in [4, 5] {
            assert!(!opaque(tile, 8, 0) && opaque(tile, 8, 15) && opaque(tile, 0, 8));
        }
        for tile in [6, 7] {
            assert!(!opaque(tile, 0, 8) && opaque(tile, 15, 8) && opaque(tile, 8, 0));
        }
        for tile in [8, 9] {
            assert!(!opaque(tile, 8, 0) && !opaque(tile, 0, 8) && opaque(tile, 15, 15));
        }
        for tile in [10, 11] {
            assert!(!opaque(tile, 0, 0) && opaque(tile, 8, 0) && opaque(tile, 0, 8));
        }
    }
}
