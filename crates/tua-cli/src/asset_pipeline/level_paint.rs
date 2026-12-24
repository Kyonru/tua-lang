use super::{key, Level, Marker};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Component, Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Layer {
    pub(super) source: String,
    palette: BTreeMap<String, Rule>,
}

impl Layer {
    pub(super) fn owns(&self, prefab: &str) -> bool {
        self.palette.values().any(|rule| rule.prefab == prefab)
    }

    /// The prefab keys the palette maps to, placed or not.
    pub(super) fn prefabs(&self) -> impl Iterator<Item = &str> {
        self.palette.values().map(|rule| rule.prefab.as_str())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rule {
    pub(super) prefab: String,
    pub(super) count: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HeightMap {
    pub(super) source: String,
    pub(super) min: f64,
    pub(super) max: f64,
}

/// A PNG height map stays an image: the game decodes it at load, so the bake
/// copies it beside the generated module instead of writing its heights out.
pub(super) struct HeightImage {
    pub(super) path: PathBuf,
    pub(super) min: f64,
    pub(super) max: f64,
    pub(super) bits: u8,
    /// World heights of the corners, row by row, for checks and previews.
    pub(super) rows: Vec<Vec<f64>>,
}

/// The red channel of each pixel, and the bit depth it was stored at.
pub(super) fn decode_heights(path: &Path) -> Result<(usize, usize, u8, Vec<u16>), String> {
    let mut decoder = png::Decoder::new(File::open(path).map_err(|e| e.to_string())?);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader.output_buffer_size();
    if size > 64 * 1024 * 1024 {
        return Err("height map exceeds 64 MiB decoded".into());
    }
    let mut bytes = vec![0; size];
    let info = reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    let (bits, step) = match info.bit_depth {
        png::BitDepth::Sixteen => (16, 2),
        _ => (8, 1),
    };
    let red = bytes[..info.buffer_size()]
        .chunks_exact(info.color_type.samples() * step)
        .map(|pixel| match step {
            2 => u16::from_be_bytes([pixel[0], pixel[1]]),
            _ => u16::from(pixel[0]),
        })
        .collect();
    Ok((info.width as usize, info.height as usize, bits, red))
}

/// Read the height map, if there is one, and return its size in pixels: one
/// pixel per grid corner. A PGM becomes baked corner heights, and a PNG stays
/// an image for the game to decode.
pub(super) fn heights(
    level: &mut Level,
    root: &Path,
    inputs: &[PathBuf],
) -> Result<Option<(usize, usize)>, String> {
    let Some(map) = level.height_map.take() else {
        return Ok(None);
    };
    if level.corner_heights.is_some() || map.min > map.max || !(map.max - map.min).is_finite() {
        return Err(
            "heightMap needs an ordered finite range and exclusive ownership of corner heights"
                .into(),
        );
    }
    let path = resolve(root, &map.source, inputs)?;
    let scale = |value: f64, top: f64| map.min + (map.max - map.min) * (value / top);
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        if map.min == map.max {
            return Err(format!(
                "PNG heightMap.max ({}) must be greater than heightMap.min ({})",
                map.max, map.min
            ));
        }
        let (width, height, bits, red) =
            decode_heights(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let top = if bits == 16 { 65535.0 } else { 255.0 };
        let rows = red
            .chunks(width.max(1))
            .map(|row| row.iter().map(|&v| scale(f64::from(v), top)).collect())
            .collect();
        level.height_image = Some(HeightImage {
            path,
            min: map.min,
            max: map.max,
            bits,
            rows,
        });
        return Ok(Some((width, height)));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = Vec::<Vec<f64>>::new();
    let (width, height, _) = super::super::pgm::decode(&bytes, |i, _, width, max, v| {
        if i % width == 0 {
            rows.push(Vec::new());
        }
        rows.last_mut().unwrap().push(scale(v as f64, max as f64));
    })
    .map_err(|e| format!("{}: {e}", path.display()))?;
    level.corner_heights = Some(rows);
    Ok(Some((width, height)))
}

pub(super) fn resolve(root: &Path, source: &str, inputs: &[PathBuf]) -> Result<PathBuf, String> {
    if !Path::new(source)
        .components()
        .all(|p| matches!(p, Component::Normal(_)))
    {
        return Err(format!("expected a relative layer path, got {source:?}"));
    }
    let path = root.join(source);
    inputs
        .iter()
        .find(|p| **p == path)
        .cloned()
        .ok_or_else(|| format!("declare {source:?} in pipeline inputs"))
}

fn fraction(seed: &mut u32) -> f64 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    f64::from(*seed) / 4294967296.0
}

fn paint(
    level: &mut Level,
    layer: Layer,
    name: &str,
    root: &Path,
    inputs: &[PathBuf],
    legend: &mut String,
) -> Result<(), String> {
    let path = resolve(root, &layer.source, inputs)?;
    let decode = || -> Result<_, String> {
        let mut decoder = png::Decoder::new(File::open(&path).map_err(|e| e.to_string())?);
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        if (reader.info().width, reader.info().height) != (level.width, level.height) {
            return Err(format!(
                "expected {} x {} pixels",
                level.width, level.height
            ));
        }
        let size = reader.output_buffer_size();
        if size > 64 * 1024 * 1024 {
            return Err("layer exceeds 64 MiB decoded".into());
        }
        let mut bytes = vec![0; size];
        let info = reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
        if info.bit_depth != png::BitDepth::Eight {
            return Err("expected at most 8 bits per channel".into());
        }
        Ok((bytes, info))
    };
    let (bytes, info) = decode().map_err(|e| format!("{}: {e}", path.display()))?;
    let mut palette = BTreeMap::new();
    for (hex, rule) in layer.palette {
        let rgb = hex
            .strip_prefix('#')
            .filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|s| u32::from_str_radix(s, 16).ok())
            .ok_or_else(|| format!("{name}: invalid color {hex:?}"))?;
        if !key(&rule.prefab)
            || (name == "props" && rule.count.is_some())
            || matches!(rule.count, Some(0))
        {
            return Err(format!("{name}: invalid rule for {hex}"));
        }
        legend.push_str(&format!(
            "{name} {hex} {} x{}\n",
            rule.prefab,
            rule.count.unwrap_or(1)
        ));
        if palette.insert(rgb, rule).is_some() {
            return Err(format!("{name}: duplicate color {hex}"));
        }
    }
    for (i, pixel) in bytes[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .enumerate()
    {
        let (r, g, b, a) = match pixel {
            [v] => (*v, *v, *v, 255),
            [v, a] => (*v, *v, *v, *a),
            [r, g, b] => (*r, *g, *b, 255),
            [r, g, b, a] => (*r, *g, *b, *a),
            _ => unreachable!(),
        };
        if a == 0 {
            continue;
        }
        let column = (i % level.width as usize) as u32;
        let row = (i / level.width as usize) as u32;
        let rgb = u32::from_be_bytes([0, r, g, b]);
        let rule = palette.get(&rgb).filter(|_| a == 255).ok_or_else(|| {
            format!(
                "{}: pixel ({column}, {row}) unexpected RGBA ({r}, {g}, {b}, {a})",
                path.display()
            )
        })?;
        place(level, rule, name, column, row)?;
    }
    Ok(())
}

pub(super) fn place(
    level: &mut Level,
    rule: &Rule,
    name: &str,
    column: u32,
    row: u32,
) -> Result<(), String> {
    let id = format!("{name}:{column}:{row}");
    let mut seed = id.bytes().fold(2166136261 ^ level.seed, |s, b| {
        (s ^ u32::from(b)).wrapping_mul(16777619)
    });
    let count = rule.count.unwrap_or(1);
    if level.markers.len() + usize::from(count) > 100_000 {
        return Err(format!("{name}: exceeds 100000 placements"));
    }
    for index in 0..count {
        let mut marker = Marker {
            id: id.clone(),
            prefab: rule.prefab.clone(),
            column,
            row,
            offset: None,
            heading: None,
            numbers: Default::default(),
            refs: Default::default(),
            points: None,
        };
        if name == "cover" {
            marker.id = format!("{id}:{index}");
            marker.offset = Some([fraction(&mut seed), fraction(&mut seed)]);
        }
        level.markers.push(marker);
    }
    Ok(())
}

pub(super) fn read(level: &mut Level, root: &Path, inputs: &[PathBuf]) -> Result<String, String> {
    if level.props.is_some() && !level.markers.is_empty() {
        return Err("choose one source for props: markers or a painted props layer".into());
    }
    let mut legend = String::new();
    for (name, layer) in [("props", level.props.take()), ("cover", level.cover.take())] {
        if let Some(layer) = layer {
            paint(level, layer, name, root, inputs, &mut legend)?;
        }
    }
    Ok(legend)
}
