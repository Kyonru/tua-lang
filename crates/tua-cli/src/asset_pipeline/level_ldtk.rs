//! Read selected semantic layers of LDtk 1.5.3 into the shared level bake.
use super::{ground, key, paint, terrace, tiles, Level, Marker};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;
use std::{
    collections::{btree_map, BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    source: String,
    level: String,
    entities: Option<Entities>,
    cover: Option<Cover>,
    paths: Option<Paths>,
    terrace: Option<Terrain>,
    paint: Option<Painted>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entities {
    layer: String,
    prefabs: BTreeMap<String, EntityRule>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntityRule {
    prefab: String,
    heading: Option<String>,
    #[serde(default)]
    numbers: Vec<String>,
    #[serde(default)]
    refs: Vec<String>,
    points: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Paths {
    layer: String,
    definitions: BTreeMap<String, PathRule>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathRule {
    name: String,
    points: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cover {
    layer: String,
    values: BTreeMap<u32, paint::Rule>,
}
/// An IntGrid layer painted with terrace hardness: each value maps to a
/// hardness from 0 to 1, or to "slope", "ramp" or "wall". Value 0, the
/// unpainted cells, takes the terrace's own hardness unless it is mapped.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Terrain {
    layer: String,
    values: BTreeMap<u32, Value>,
}
/// Layers that hold tiles, drawn into the ground's texture in LDtk's order.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Painted {
    layers: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Project {
    json_version: String,
    dummy_world_iid: Option<String>,
    levels: Vec<Entry>,
    #[serde(default)]
    worlds: Vec<World>,
    #[serde(default)]
    defs: Defs,
}
#[derive(Default, Deserialize)]
struct Defs {
    #[serde(default)]
    tilesets: Vec<Tileset>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tileset {
    uid: i64,
    identifier: String,
    rel_path: Option<String>,
    embed_atlas: Option<String>,
    tile_grid_size: u64,
}
#[derive(Deserialize)]
struct World {
    iid: Option<String>,
    levels: Vec<Entry>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    identifier: String,
    iid: String,
    px_wid: u32,
    px_hei: u32,
    external_rel_path: Option<String>,
    layer_instances: Option<Vec<Value>>,
}
#[derive(Deserialize)]
struct Grid {
    #[serde(rename = "__gridSize")]
    size: u32,
    #[serde(rename = "__cWid")]
    width: u32,
    #[serde(rename = "__cHei")]
    height: u32,
    #[serde(rename = "__pxTotalOffsetX")]
    dx: i32,
    #[serde(rename = "__pxTotalOffsetY")]
    dy: i32,
}
impl Grid {
    fn position(&self, x: f64, y: f64) -> [f64; 2] {
        [
            (x + f64::from(self.dx)) / f64::from(self.size),
            (y + f64::from(self.dy)) / f64::from(self.size),
        ]
    }
}
#[derive(Deserialize)]
struct Entity {
    #[serde(rename = "__identifier")]
    name: String,
    iid: String,
    px: [i32; 2],
    #[serde(rename = "fieldInstances")]
    fields: Vec<Field>,
}
#[derive(Deserialize)]
struct Field {
    #[serde(rename = "__identifier")]
    name: String,
    #[serde(rename = "__type")]
    kind: String,
    #[serde(rename = "__value")]
    value: Value,
}

fn file<T: DeserializeOwned>(path: &Path) -> Result<T, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}
fn layer<'a>(layers: &'a [Value], name: &str, kind: &str) -> Result<&'a Value, String> {
    let mut found = layers
        .iter()
        .filter(|v| v["__identifier"].as_str() == Some(name));
    let value = found
        .next()
        .ok_or_else(|| format!("missing layer {name:?}"))?;
    if found.next().is_some() || value["__type"].as_str() != Some(kind) {
        return Err(format!("expected one {kind} layer named {name:?}"));
    }
    Ok(value)
}
fn grid(value: &Value, pixels: [u32; 2], level: &Level) -> Result<Grid, String> {
    let g: Grid = Grid::deserialize(value).map_err(|e| e.to_string())?;
    if g.size == 0
        || g.width != level.width
        || g.height != level.height
        || g.width.checked_mul(g.size) != Some(pixels[0])
        || g.height.checked_mul(g.size) != Some(pixels[1])
    {
        let size = g.size.max(1);
        return Err(format!(
            "mapped layer and manifest must share grid dimensions and level extent: the manifest grid is {} x {} cells, so with this layer's {size}-pixel grid set the LDtk level to {} x {} pixels (it is {} x {})",
            level.width,
            level.height,
            level.width.saturating_mul(size),
            level.height.saturating_mul(size),
            pixels[0],
            pixels[1]
        ));
    }
    Ok(g)
}
fn inside(level: &Level, [x, z]: [f64; 2]) -> bool {
    x >= 0. && z >= 0. && x < f64::from(level.width) && z < f64::from(level.height)
}
impl Entity {
    fn field(&self, name: &str) -> Result<&Field, String> {
        self.fields
            .iter()
            .find(|f| f.name == name)
            .ok_or_else(|| format!("{}: missing field {name:?}", self.iid))
    }
    fn marker(&self, rule: &EntityRule, g: &Grid, level: &Level) -> Result<Marker, String> {
        let [x, z] = g.position(self.px[0].into(), self.px[1].into());
        if !inside(level, [x, z]) {
            return Err(format!("{}: pivot falls outside level", self.iid));
        }
        let mut heading = None;
        if let Some(name) = &rule.heading {
            let f = self.field(name)?;
            if matches!(f.kind.as_str(), "Float" | "Int") {
                heading = f.value.as_f64();
            }
            if heading.is_none() {
                return Err(format!("{}.{name}: expected numeric degrees", self.iid));
            }
        }
        let mut numbers = BTreeMap::new();
        for name in &rule.numbers {
            let field = self.field(name)?;
            let value = field
                .value
                .as_f64()
                .filter(|_| matches!(field.kind.as_str(), "Float" | "Int"))
                .ok_or_else(|| format!("{}.{name}: expected numeric field", self.iid))?;
            numbers.insert(name.clone(), value);
        }
        Ok(Marker {
            numbers,
            refs: BTreeMap::new(),
            id: self.iid.clone(),
            prefab: rule.prefab.clone(),
            column: x as u32,
            row: z as u32,
            offset: Some([x.fract(), z.fract()]),
            heading,
            points: rule
                .points
                .as_ref()
                .map(|name| self.points(name, g, level))
                .transpose()?,
        })
    }
    fn points(&self, name: &str, g: &Grid, level: &Level) -> Result<Vec<[f64; 2]>, String> {
        let mut points = Vec::new();
        let f = self.field(name)?;
        let entries = f
            .value
            .as_array()
            .filter(|_| f.kind == "Array<Point>")
            .ok_or_else(|| format!("{}.{name}: expected Array<Point>", self.iid))?;
        for (i, entry) in entries.iter().enumerate() {
            let coord = |axis: &str| {
                entry[axis]
                    .as_i64()
                    .map(|n| (n as f64 + 0.5) * f64::from(g.size))
                    .ok_or_else(|| format!("{}.{name}[{i}]: expected grid {axis}", self.iid))
            };
            let p = g.position(coord("cx")?, coord("cy")?);
            if !inside(level, p) {
                return Err(format!("{}.{name}[{i}]: point outside level", self.iid));
            }
            points.push([
                level.origin.x + p[0] * level.units_per_cell,
                level.origin.z + p[1] * level.units_per_cell,
            ]);
        }
        Ok(points)
    }
}
impl Source {
    /// The prefab keys the entity and cover rules map to, placed or not.
    pub(super) fn prefabs(&self) -> impl Iterator<Item = &str> {
        let entities = self.entities.iter().flat_map(|e| e.prefabs.values());
        let cover = self.cover.iter().flat_map(|c| c.values.values());
        entities
            .map(|rule| rule.prefab.as_str())
            .chain(cover.map(|rule| rule.prefab.as_str()))
    }

    // Derive the type from the manifest even when no instances are placed.
    // A present table guarantees only the keys common to every rule emitting it.
    pub(super) fn placement_fields(&self) -> String {
        let Some(entities) = &self.entities else {
            return String::new();
        };
        let mut fields = String::new();
        for (name, ty) in [("numbers", "number"), ("refs", "string")] {
            let mut counts = BTreeMap::new();
            let mut tables = 0;
            for rule in entities.prefabs.values() {
                let keys = if name == "refs" {
                    &rule.refs
                } else {
                    &rule.numbers
                };
                if !keys.is_empty() {
                    tables += 1;
                    for key in keys {
                        *counts.entry(key).or_insert(0) += 1;
                    }
                }
            }
            if tables > 0 {
                fields.push_str(&format!(", {name}: {{ "));
                for (key, count) in counts {
                    let optional = if count == tables { "" } else { "?" };
                    fields.push_str(&format!("[\"{key}\"]: {ty}{optional}, "));
                }
                fields.push_str(&format!("[string]: {ty}? }}?"));
            }
        }
        fields
    }

    pub(super) fn describe(&self, report: &mut String) {
        for (role, layer) in [
            ("entities", self.entities.as_ref().map(|v| &v.layer)),
            ("cover", self.cover.as_ref().map(|v| &v.layer)),
            ("paths", self.paths.as_ref().map(|v| &v.layer)),
            ("terrace layer", self.terrace.as_ref().map(|v| &v.layer)),
        ] {
            if let Some(layer) = layer {
                report.push_str(&format!(
                    "{role}: {} [{}] {layer}\n",
                    self.source, self.level
                ));
            }
        }
        if let Some(painted) = &self.paint {
            report.push_str(&format!(
                "ground layers: {} [{}] {}\n",
                self.source,
                self.level,
                painted.layers.join(", ")
            ));
        }
    }
    pub(super) fn validate_owners(&self, level: &Level) -> Result<(), String> {
        if self.entities.is_none()
            && self.cover.is_none()
            && self.paths.is_none()
            && self.terrace.is_none()
            && self.paint.is_none()
        {
            return Err("ldtk needs an entities, cover, paths, terrace or paint mapping".into());
        }
        if self.cover.is_some() && level.cover.is_some() {
            return Err("choose a single owner for the cover layer".into());
        }
        if let Some(entities) = &self.entities {
            for rule in entities.prefabs.values() {
                let mut names = BTreeSet::new();
                for name in &rule.numbers {
                    if !key(name) || !names.insert(name) {
                        return Err(format!(
                            "{}: invalid or duplicate numeric field {name:?}",
                            rule.prefab
                        ));
                    }
                }
                for name in &rule.refs {
                    if !key(name) || !names.insert(name) {
                        return Err(format!(
                            "{}: invalid or duplicate reference field {name:?}",
                            rule.prefab
                        ));
                    }
                }
                if level
                    .props
                    .as_ref()
                    .is_some_and(|props| props.owns(&rule.prefab))
                    || level.markers.iter().any(|m| m.prefab == rule.prefab)
                {
                    return Err(format!(
                        "{} [{}] {}: multiple prop sources for prefab {:?}",
                        self.source, self.level, entities.layer, rule.prefab
                    ));
                }
            }
        }
        Ok(())
    }
    pub(super) fn read(
        self,
        level: &mut Level,
        root: &Path,
        inputs: &[PathBuf],
    ) -> Result<(), String> {
        let mut path = paint::resolve(root, &self.source, inputs)?;
        let mut project: Project = file(&path)?;
        let folder = path.parent().unwrap().to_path_buf();
        if project.json_version != "1.5.3" {
            return Err(format!(
                "{}: unsupported LDtk version {:?}, expected 1.5.3",
                path.display(),
                project.json_version
            ));
        }
        let mut matches = project
            .levels
            .into_iter()
            .map(|level| (project.dummy_world_iid.as_deref(), level))
            .chain(project.worlds.iter_mut().flat_map(|w| {
                let world = w.iid.as_deref();
                w.levels.drain(..).map(move |level| (world, level))
            }))
            .filter(|(_, level)| level.identifier == self.level);
        let (world, mut entry) = matches
            .next()
            .ok_or_else(|| format!("{}: missing level {:?}", path.display(), self.level))?;
        if matches.next().is_some() {
            return Err(format!("ambiguous LDtk level {:?}", self.level));
        }
        if let Some(rel) = &entry.external_rel_path {
            path = paint::resolve(&folder, rel, inputs)?;
            let external: Entry = file(&path)?;
            if external.iid != entry.iid || external.identifier != entry.identifier {
                return Err(format!(
                    "{}: external level identity mismatch",
                    path.display()
                ));
            }
            entry = external;
        }
        let context = |msg: String| format!("{} [{}]: {msg}", path.display(), self.level);
        let layers = entry
            .layer_instances
            .ok_or_else(|| context("missing layerInstances".into()))?;
        let pixels = [entry.px_wid, entry.px_hei];
        level.ldtk_pixels = Some(pixels);
        if let Some(config) = self.entities {
            let err = |msg: String| context(format!("{}: {msg}", config.layer));
            let l = layer(&layers, &config.layer, "Entities").map_err(&err)?;
            let g = grid(l, pixels, level).map_err(&err)?;
            let entities: Vec<Entity> =
                Vec::deserialize(&l["entityInstances"]).map_err(|e| err(e.to_string()))?;
            for rule in config.prefabs.values() {
                if !key(&rule.prefab) {
                    return Err(err(format!("invalid prefab {:?}", rule.prefab)));
                }
            }
            // Resolve after indexing the mapped layer so forward references
            // work and an unrelated marker with a matching ID cannot bind.
            let mut mapped = BTreeSet::new();
            if config.prefabs.values().any(|rule| !rule.refs.is_empty()) {
                mapped.extend(
                    entities
                        .iter()
                        .filter(|e| config.prefabs.contains_key(&e.name))
                        .map(|e| e.iid.as_str()),
                );
            }
            for e in &entities {
                let Some(rule) = config.prefabs.get(&e.name) else {
                    continue;
                };
                let mut marker = e.marker(rule, &g, level).map_err(&err)?;
                for name in &rule.refs {
                    let field = e.field(name).map_err(&err)?;
                    let target = &field.value;
                    let invalid = || {
                        err(format!(
                            "{}.{name}: expected an EntityRef to a mapped entity in this layer",
                            e.iid
                        ))
                    };
                    let id = target["entityIid"].as_str().ok_or_else(invalid)?;
                    if field.kind != "EntityRef"
                        || world.is_none()
                        || target["worldIid"].as_str() != world
                        || target["levelIid"] != entry.iid
                        || !l["iid"].is_string()
                        || target["layerIid"] != l["iid"]
                        || !mapped.contains(id)
                    {
                        return Err(invalid());
                    }
                    marker.refs.insert(name.clone(), id.to_owned());
                }
                level.markers.push(marker);
            }
        }
        if let Some(config) = self.paths {
            let err = |msg: String| context(format!("{}: {msg}", config.layer));
            let l = layer(&layers, &config.layer, "Entities").map_err(err)?;
            let g = grid(l, pixels, level).map_err(err)?;
            let entities: Vec<Entity> =
                Vec::deserialize(&l["entityInstances"]).map_err(|e| err(e.to_string()))?;
            for (definition, rule) in config.definitions {
                if !key(&rule.name) {
                    return Err(err(format!("invalid path name {:?}", rule.name)));
                }
                let mut matching = entities.iter().filter(|e| e.name == definition);
                let entity = matching
                    .next()
                    .ok_or_else(|| err(format!("missing path entity {definition:?}")))?;
                if matching.next().is_some() {
                    return Err(err(format!("multiple path entities named {definition:?}")));
                }
                let mut points = entity.points(&rule.points, &g, level).map_err(err)?;
                points.dedup();
                if points.len() < 2 {
                    return Err(err(format!(
                        "{}.{}: path needs two distinct points",
                        entity.iid, rule.points
                    )));
                }
                if level.paths.insert(rule.name.clone(), points).is_some() {
                    return Err(err(format!("duplicate path {:?}", rule.name)));
                }
            }
        }
        if let Some(config) = self.cover {
            let err = |msg: String| context(format!("{}: {msg}", config.layer));
            let l = layer(&layers, &config.layer, "IntGrid").map_err(&err)?;
            let g = grid(l, pixels, level).map_err(&err)?;
            let cells: Vec<u32> =
                Vec::deserialize(&l["intGridCsv"]).map_err(|e| err(e.to_string()))?;
            if cells.len() as u64 != u64::from(g.width) * u64::from(g.height) {
                return Err(err("invalid intGridCsv length".into()));
            }
            for (&value, rule) in &config.values {
                if value == 0 || !key(&rule.prefab) || rule.count == Some(0) {
                    return Err(err(format!("invalid rule for IntGrid value {value}")));
                }
            }
            for (i, value) in cells.into_iter().enumerate() {
                let Some(rule) = config.values.get(&value) else {
                    continue;
                };
                let [x, z] = g.position(
                    (i % g.width as usize) as f64 * f64::from(g.size),
                    (i / g.width as usize) as f64 * f64::from(g.size),
                );
                if !inside(level, [x, z])
                    || x + 1. > f64::from(level.width)
                    || z + 1. > f64::from(level.height)
                {
                    return Err(err(format!("intGridCsv[{i}] falls outside level")));
                }
                let start = level.markers.len();
                paint::place(level, rule, "cover", x as u32, z as u32).map_err(&err)?;
                for marker in &mut level.markers[start..] {
                    let [ox, oz] = marker.offset.unwrap();
                    marker.offset = Some([ox + x.fract(), oz + z.fract()]);
                }
            }
        }
        if let Some(config) = self.terrace {
            let err = |msg: String| context(format!("{}: {msg}", config.layer));
            let l = layer(&layers, &config.layer, "IntGrid").map_err(&err)?;
            let g = grid(l, pixels, level).map_err(&err)?;
            if g.dx != 0 || g.dy != 0 {
                return Err(err(
                    "the terrace layer must not be offset from the level".into()
                ));
            }
            let cells: Vec<u32> =
                Vec::deserialize(&l["intGridCsv"]).map_err(|e| err(e.to_string()))?;
            if cells.len() as u64 != u64::from(g.width) * u64::from(g.height) {
                return Err(err("invalid intGridCsv length".into()));
            }
            let mut values = BTreeMap::new();
            for (&value, hardness) in &config.values {
                let parsed = terrace::Hardness::parse(hardness).ok_or_else(|| {
                    err(format!(
                        "terrace value {value} must be a hardness from 0 to 1, or \"slope\", \"ramp\" or \"wall\", not {hardness}"
                    ))
                })?;
                values.insert(value, parsed);
            }
            let width = g.width as usize;
            let unpainted = values.get(&0).copied();
            let count = cells.iter().filter(|&&value| value != 0).count();
            let painted = cells
                .iter()
                .enumerate()
                .map(|(i, &value)| match value {
                    0 => Ok(unpainted),
                    _ => values.get(&value).copied().map(Some).ok_or_else(|| {
                        err(format!(
                            "the cell at column {}, row {} has IntGrid value {value}, which ldtk.terrace.values does not map",
                            i % width,
                            i / width
                        ))
                    }),
                })
                .collect::<Result<Vec<_>, _>>()?;
            level.terrain = Some(terrace::Painted {
                cells: painted,
                count,
                source: format!("{} [{}] {}", self.source, self.level, config.layer),
            });
        }
        if let Some(config) = self.paint {
            // The texture stretches over the whole grid, so it keeps the
            // grid's shape.
            let [width, height] = pixels.map(u64::from);
            if width * u64::from(level.height) != height * u64::from(level.width) || width == 0 {
                let per = (pixels[0] / level.width).max(1);
                return Err(context(format!(
                    "the level is {} x {} pixels, a different shape from the {} x {} grid its painted layers cover: set it to {} x {} pixels",
                    pixels[0],
                    pixels[1],
                    level.width,
                    level.height,
                    level.width * per,
                    level.height * per
                )));
            }
            let mut canvas = tiles::Canvas::new(pixels[0] as usize, pixels[1] as usize);
            let mut named = BTreeSet::new();
            for name in &config.layers {
                if !named.insert(name.as_str()) {
                    return Err(context(format!("ldtk.paint names {name:?} twice")));
                }
                let count = layers
                    .iter()
                    .filter(|v| v["__identifier"].as_str() == Some(name))
                    .count();
                if count != 1 {
                    return Err(context(match count {
                        0 => format!("missing layer {name:?}"),
                        _ => format!("more than one layer is named {name:?}"),
                    }));
                }
            }
            if named.is_empty() {
                return Err(context("ldtk.paint needs at least one layer".into()));
            }
            // A sheet is read once, however many layers draw from it.
            let mut sheets = BTreeMap::new();
            // LDtk lists the top layer first, so draw from the end.
            for value in layers.iter().rev() {
                let Some(name) = value["__identifier"]
                    .as_str()
                    .filter(|name| named.contains(name))
                else {
                    continue;
                };
                let err = |msg: String| context(format!("{name}: {msg}"));
                let kind = value["__type"].as_str().unwrap_or_default();
                let field = match kind {
                    "Tiles" => "gridTiles",
                    "IntGrid" | "AutoLayer" => "autoLayerTiles",
                    _ => {
                        return Err(err(format!(
                            "ldtk.paint draws Tiles, IntGrid and Auto layers, which hold tiles; this is an {kind} layer"
                        )))
                    }
                };
                let Some(uid) = value["__tilesetDefUid"].as_i64() else {
                    return Err(err(
                        "the layer has no tileset, so it holds no tiles: choose one in its LDtk layer settings".into(),
                    ));
                };
                let set = project
                    .defs
                    .tilesets
                    .iter()
                    .find(|set| set.uid == uid)
                    .ok_or_else(|| err(format!("missing tileset {uid}")))?;
                let size = value["__gridSize"].as_u64().unwrap_or_default();
                if set.tile_grid_size != size {
                    return Err(err(format!(
                        "tileset {} has {}-pixel tiles and the layer a {size}-pixel grid; give them one size",
                        set.identifier, set.tile_grid_size
                    )));
                }
                let rel = set
                    .rel_path
                    .as_deref()
                    .filter(|_| set.embed_atlas.is_none())
                    .ok_or_else(|| {
                        err(format!(
                            "tileset {} has no image file; ldtk.paint draws tilesets made from PNG files",
                            set.identifier
                        ))
                    })?;
                let sheet = match sheets.entry(uid) {
                    btree_map::Entry::Occupied(sheet) => sheet.into_mut(),
                    btree_map::Entry::Vacant(slot) => {
                        let (width, height, rgba) = paint::resolve(&folder, rel, inputs)
                            .and_then(|path| {
                                ground::decode_paint(&path)
                                    .map_err(|e| format!("{}: {e}", path.display()))
                            })
                            .map_err(|e| err(format!("tileset {}: {e}", set.identifier)))?;
                        slot.insert(tiles::Image {
                            width,
                            height,
                            rgba,
                        })
                    }
                };
                let Some(list) = value.get(field) else {
                    return Err(err(
                        "LDtk has not laid this layer's tiles yet: open the project in LDtk and save it"
                            .into(),
                    ));
                };
                let list: Vec<tiles::Tile> =
                    Vec::deserialize(list).map_err(|e| err(format!("{field}: {e}")))?;
                let offset = ["__pxTotalOffsetX", "__pxTotalOffsetY"]
                    .map(|key| value[key].as_i64().unwrap_or_default());
                canvas
                    .draw(sheet, size as usize, offset, &list)
                    .map_err(err)?;
            }
            level.ground_layers = Some(canvas);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn placement_types_require_only_keys_shared_by_rules_emitting_each_table() {
        let source: Source = serde_json::from_value(json!({
            "source": "map.ldtk",
            "level": "Depot",
            "entities": {
                "layer": "Objects",
                "prefabs": {
                    "Gate": {"prefab": "gate"},
                    "Switch": {"prefab": "plate", "refs": ["Door"], "numbers": ["Rate"]},
                    "Alarm": {"prefab": "alarm", "refs": ["Door", "Bell"], "numbers": ["Range"]}
                }
            }
        }))
        .unwrap();
        let mut prefabs: Vec<_> = source.prefabs().collect();
        prefabs.sort_unstable();
        assert_eq!(prefabs, ["alarm", "gate", "plate"], "placed or not");
        let fields = source.placement_fields();
        assert!(fields.contains(r#"["Door"]: string,"#));
        assert!(fields.contains(r#"["Bell"]: string?"#));
        for key in ["Rate", "Range"] {
            assert!(fields.contains(&format!("[\"{key}\"]: number?")));
        }
        assert!(fields.contains("[string]: string?"));
        assert!(fields.contains("[string]: number?"));
    }

    #[test]
    fn entity_tracks_its_pivot_and_checks_mapped_fields() {
        let mut level: Level = serde_json::from_value(json!({
            "version":1,"width":3,"height":2,"origin":{"x":-3,"z":11},"unitsPerCell":2
        }))
        .unwrap();
        super::super::resolve_grid(&mut level, None).unwrap();
        let grid = Grid {
            size: 16,
            width: 3,
            height: 2,
            dx: 2,
            dy: -1,
        };
        let mut entity: Entity = serde_json::from_value(json!({
            "__identifier":"Mill","iid":"stable","px":[6,9],"__pivot":[0.25,0.75],
            "fieldInstances":[{"__identifier":"Bends","__type":"Array<Point>","__value":[]},
                {"__identifier":"Rate","__type":"Float","__value":1.5}]
        }))
        .unwrap();
        let rule = EntityRule {
            prefab: "mill".into(),
            heading: None,
            numbers: vec!["Rate".into()],
            refs: vec![],
            points: Some("Bends".into()),
        };
        let first = entity.marker(&rule, &grid, &level).unwrap();
        assert_eq!(first.offset, Some([0.5, 0.5]));
        assert_eq!(first.points, Some(Vec::new()));
        assert_eq!(first.numbers["Rate"], 1.5);
        entity.fields[1].kind = "String".into();
        assert!(entity
            .marker(&rule, &grid, &level)
            .err()
            .unwrap()
            .contains("stable.Rate"));
        entity.fields[1].kind = "Int".into();
        entity.fields[1].value = json!(2);
        assert_eq!(
            entity.marker(&rule, &grid, &level).unwrap().numbers["Rate"],
            2.
        );
        entity.px = [22, 9];
        let moved = entity.marker(&rule, &grid, &level).unwrap();
        assert_eq!((moved.id, moved.column, moved.row), (first.id, 1, 0));
        entity.fields[0].kind = "Array<String>".into();
        assert!(entity
            .marker(&rule, &grid, &level)
            .err()
            .unwrap()
            .contains("stable.Bends"));
    }
}
