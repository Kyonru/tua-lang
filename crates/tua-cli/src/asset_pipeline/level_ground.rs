//! The ground's colors and the top-down preview of a level.
//!
//! A manifest's `ground` style follows `Scene3D.groundMesh`: height bands,
//! cliff colors on steep facets, a painted image and a speckle. The bake
//! writes it into the generated module for the game, and draws the preview
//! with the same rules, so the preview colors each facet as the game does,
//! terraces and their walls included.
use super::paint::resolve;
use super::terrace::{contour, Shape, Wall};
use super::tiles::{Canvas, Image};
use serde::Deserialize;
use std::fmt::Write as _;
use std::fs::File;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Style {
    bands: Vec<Band>,
    /// Degrees from flat; facets steeper than this take their band's cliff
    /// color. The default, 45, is Scene3D's walking limit.
    cliff_angle: Option<f64>,
    paint: Option<String>,
    paint_edges: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Band {
    top: Option<f64>,
    color: String,
    cliff: Option<String>,
    speckle: Option<Speckle>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Speckle {
    color: String,
    share: f64,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Preview {
    pixels_per_cell: Option<u32>,
}

type Rgb = [u8; 3];

struct CheckedBand {
    top: f64,
    color: Rgb,
    cliff: Option<Rgb>,
    speckle: Option<(Rgb, f64)>,
}

pub(super) struct Paint {
    /// The file the paint comes from, unless LDtk layers are drawn over it.
    path: Option<PathBuf>,
    image: Image,
}

impl Paint {
    pub(super) fn image(&self) -> &Image {
        &self.image
    }
}

pub(super) struct Checked {
    bands: Vec<CheckedBand>,
    cliff_degrees: f64,
    paint: Option<Paint>,
    /// "pixel" or "facet", when the manifest names one; by pixel otherwise.
    paint_edges: Option<&'static str>,
}

fn rgb(value: &str, name: &str) -> Result<Rgb, String> {
    value
        .strip_prefix('#')
        .filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|s| u32::from_str_radix(s, 16).ok())
        .map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8])
        .ok_or_else(|| format!("{name} must be a color like \"#8FC966\", got {value:?}"))
}

pub(super) fn decode_paint(path: &Path) -> Result<(usize, usize, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(File::open(path).map_err(|e| e.to_string())?);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let size = reader.output_buffer_size();
    if size > 64 * 1024 * 1024 {
        return Err("paint exceeds 64 MiB decoded".into());
    }
    let mut bytes = vec![0; size];
    let info = reader.next_frame(&mut bytes).map_err(|e| e.to_string())?;
    let rgba = bytes[..info.buffer_size()]
        .chunks_exact(info.color_type.samples())
        .flat_map(|p| match *p {
            [v] => [v, v, v, 255],
            [v, a] => [v, v, v, a],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a] => [r, g, b, a],
            _ => unreachable!(),
        })
        .collect();
    Ok((info.width as usize, info.height as usize, rgba))
}

impl Style {
    /// Check the style as `groundMesh` would, and read its paint image.
    pub(super) fn check(self, root: &Path, inputs: &[PathBuf]) -> Result<Checked, String> {
        if self.bands.is_empty() {
            return Err("ground needs at least one band in bands".into());
        }
        let count = self.bands.len();
        let mut below = f64::NEG_INFINITY;
        let mut bands = Vec::with_capacity(count);
        for (index, band) in self.bands.into_iter().enumerate() {
            let name = format!("ground.bands[{}]", index + 1);
            let top = match band.top {
                None if index + 1 == count => f64::INFINITY,
                None => {
                    return Err(format!(
                        "{name} needs a top; only the last band may leave it out"
                    ))
                }
                Some(top) if !top.is_finite() => return Err(format!("{name}.top must be finite")),
                Some(top) if top <= below => {
                    return Err(format!("{name}.top must be above the band before it"))
                }
                Some(top) => top,
            };
            below = top;
            let speckle = match band.speckle {
                Some(s) if !(0.0..=1.0).contains(&s.share) => {
                    return Err(format!("{name}.speckle.share must be from 0 to 1"))
                }
                Some(s) => Some((rgb(&s.color, &format!("{name}.speckle.color"))?, s.share)),
                None => None,
            };
            bands.push(CheckedBand {
                top,
                color: rgb(&band.color, &format!("{name}.color"))?,
                cliff: band
                    .cliff
                    .map(|c| rgb(&c, &format!("{name}.cliff")))
                    .transpose()?,
                speckle,
            });
        }
        let cliff_degrees = self.cliff_angle.unwrap_or(45.0);
        if !(cliff_degrees > 0.0 && cliff_degrees <= 90.0) {
            return Err("ground.cliffAngle must be in degrees, above 0 and at most 90".into());
        }
        let paint_edges = match self.paint_edges.as_deref() {
            None => None,
            Some("pixel") => Some("pixel"),
            Some("facet") => Some("facet"),
            Some(_) => return Err("ground.paintEdges must be \"pixel\" or \"facet\"".into()),
        };
        let paint = match self.paint {
            Some(source) => {
                let path = resolve(root, &source, inputs)?;
                let (width, height, rgba) =
                    decode_paint(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                Some(Paint {
                    path: Some(path),
                    image: Image {
                        width,
                        height,
                        rgba,
                    },
                })
            }
            None => None,
        };
        Ok(Checked {
            bands,
            cliff_degrees,
            paint,
            paint_edges,
        })
    }
}

impl Checked {
    /// Without a style, the preview shows sand up to half a unit above the
    /// water, grass above, and rock where the ground is too steep to walk.
    pub(super) fn plain(water: f64) -> Self {
        Self {
            bands: vec![
                CheckedBand {
                    top: water + 0.5,
                    color: [0xE8, 0xD2, 0x9A],
                    cliff: None,
                    speckle: None,
                },
                CheckedBand {
                    top: f64::INFINITY,
                    color: [0x8D, 0xBF, 0x62],
                    cliff: Some([0x8C, 0x84, 0x78]),
                    speckle: None,
                },
            ],
            cliff_degrees: 45.0,
            paint: None,
            paint_edges: None,
        }
    }

    pub(super) fn paint_path(&self) -> Option<&Path> {
        self.paint.as_ref().and_then(|p| p.path.as_deref())
    }

    /// The LDtk layers drawn over the base paint, for the game. The preview
    /// keeps the base alone: LDtk draws those layers itself, over it.
    pub(super) fn layered(&self, canvas: &Canvas) -> Result<Paint, String> {
        let image = canvas.over(self.paint.as_ref().map(|p| &p.image))?;
        Ok(Paint { path: None, image })
    }

    /// Give the game `paint` from here on.
    pub(super) fn set_paint(&mut self, paint: Paint) {
        self.paint = Some(paint);
    }

    /// The style as a Lua table that `Scene3D.groundMesh` accepts.
    pub(super) fn write_module(&self, module: &mut String) {
        let color = |c: &Rgb| {
            format!(
                "{{ {}, {}, {} }}",
                f64::from(c[0]) / 255.0,
                f64::from(c[1]) / 255.0,
                f64::from(c[2]) / 255.0
            )
        };
        module.push_str("type GroundSpeckle = { color: { number }, share: number }\n");
        module.push_str(
            "type GroundBand = { top: number?, color: { number }, cliff: { number }?, speckle: GroundSpeckle? }\n",
        );
        // The field types match Scene3D's ground style exactly, so the table
        // passes to groundMesh. The paint path is typed `any` because plain
        // Lua projects have no ImageData type to name.
        module.push_str(
            "local ground: { bands: { GroundBand }, cliffAngle: number?, paint: any, paintEdges: (\"pixel\" | \"facet\")? } = {\n  bands = {\n",
        );
        for band in &self.bands {
            module.push_str("    {");
            if band.top.is_finite() {
                write!(module, " top = {},", band.top).unwrap();
            }
            write!(module, " color = {},", color(&band.color)).unwrap();
            if let Some(cliff) = &band.cliff {
                write!(module, " cliff = {},", color(cliff)).unwrap();
            }
            if let Some((speckle, share)) = &band.speckle {
                write!(
                    module,
                    " speckle = {{ color = {}, share = {share} }},",
                    color(speckle)
                )
                .unwrap();
            }
            module.push_str(" },\n");
        }
        writeln!(
            module,
            "  }},\n  cliffAngle = {},",
            self.cliff_degrees.to_radians()
        )
        .unwrap();
        if self.paint.is_some() {
            module.push_str("  paint = here .. \"/ground.png\",\n");
        }
        if let Some(edges) = self.paint_edges {
            writeln!(module, "  paintEdges = \"{edges}\",").unwrap();
        }
        module.push_str("}\n");
    }
}

/// The grid the preview draws, in world units.
pub(super) struct Grid<'a> {
    pub(super) cells: [usize; 2],
    pub(super) origin: [f64; 2],
    pub(super) spacing: f64,
    /// World heights of the corners, row by row.
    pub(super) rows: &'a [Vec<f64>],
}

// The same repeatable value in [0, 1) that `groundMesh` gives each facet.
const PRIME: i64 = 67108859;
fn speckle(i: usize, j: usize, half: i64) -> f64 {
    let mut h = (i as i64 * 7919 + j as i64 * 104729 + half * 15485863 + 1) % PRIME;
    for _ in 0..3 {
        h = (h * h + 12345) % PRIME;
    }
    h as f64 / PRIME as f64
}

impl Checked {
    /// The band a height belongs to: the first whose top is above it.
    fn band(&self, y: f64) -> &CheckedBand {
        self.bands
            .iter()
            .find(|band| y < band.top)
            .unwrap_or_else(|| self.bands.last().unwrap())
    }

    fn by_pixel(&self) -> bool {
        self.paint.is_some() && self.paint_edges != Some("facet")
    }
}

/// The color of the paint over a world point, where it is opaque enough
/// for `groundMesh` to draw it: alpha of at least one half.
fn painted(paint: &Paint, grid: &Grid, x: f64, z: f64) -> Option<Rgb> {
    let paint = &paint.image;
    let span = [
        grid.cells[0] as f64 * grid.spacing,
        grid.cells[1] as f64 * grid.spacing,
    ];
    let column = ((((x - grid.origin[0]) / span[0]) * paint.width as f64).floor() as usize)
        .min(paint.width - 1);
    let row = ((((z - grid.origin[1]) / span[1]) * paint.height as f64).floor() as usize)
        .min(paint.height - 1);
    let p = &paint.rgba[(row * paint.width + column) * 4..][..4];
    (p[3] >= 128).then_some([p[0], p[1], p[2]])
}

/// A flat triangle of the drawn ground: its corners, color and upward unit
/// normal, and whether paint drawn by pixel covers it.
struct Piece {
    corners: [[f64; 3]; 3],
    color: Rgb,
    normal: [f64; 3],
    paintable: bool,
}

/// One facet by `groundMesh`'s rules: its band's cliff color when it is
/// steep, else the paint over its center when paint colors whole facets,
/// else its band's speckle when `roll` falls under the share, else its
/// band's color. A degenerate facet draws nothing.
fn facet(
    style: &Checked,
    grid: &Grid,
    steep: f64,
    roll: f64,
    corners: [[f64; 3]; 3],
) -> Option<Piece> {
    let [a, b, c] = corners;
    let (u, v) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let mut n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if length < 1e-12 {
        return None;
    }
    if n[1] < 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    let normal = [n[0] / length, n[1] / length, n[2] / length];
    let mx = (a[0] + b[0] + c[0]) / 3.0;
    let my = (a[1] + b[1] + c[1]) / 3.0;
    let mz = (a[2] + b[2] + c[2]) / 3.0;
    let band = style.band(my);
    let cliff = band.cliff.filter(|_| normal[1] < steep);
    let color = cliff
        .or_else(|| {
            let paint = style.paint.as_ref().filter(|_| !style.by_pixel())?;
            painted(paint, grid, mx, mz)
        })
        .or_else(|| {
            band.speckle
                .filter(|&(_, share)| roll < share)
                .map(|(color, _)| color)
        })
        .unwrap_or(band.color);
    Some(Piece {
        corners,
        color,
        normal,
        paintable: cliff.is_none(),
    })
}

/// A wall's color: the cliff color of the band of the shelf above it, or
/// that band's color darkened, every other shelf darker still.
fn wall_color(style: &Checked, wall: &Wall) -> Rgb {
    let band = style.band(wall.top - 1e-6);
    let mut amount = if band.cliff.is_some() { 1.0 } else { 0.8 };
    if wall.shelf % 2 == 1 {
        amount *= 0.88;
    }
    band.cliff
        .unwrap_or(band.color)
        .map(|c| (f64::from(c) * amount + 0.5).floor() as u8)
}

/// Twice the signed area of the triangle a, b, c.
fn edge(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// A terraced ground's shelves and each grid corner's vertical and graded
/// shares.
pub(super) type Terraced<'a> = (&'a Shape, [&'a [f64]; 2]);

/// Draw the ground from above at `per_cell` pixels a cell: each facet in its
/// color, shaded by a light from the upper left, with the paint over it, a
/// line along the top of each terrace wall, and water tinted by depth.
pub(super) fn preview(
    style: &Checked,
    grid: &Grid,
    terrace: Option<Terraced>,
    water: Option<f64>,
    per_cell: usize,
) -> Result<Vec<u8>, String> {
    let [cells_x, cells_z] = grid.cells;
    let (width, height) = (cells_x * per_cell, cells_z * per_cell);
    if width * height > 4096 * 4096 {
        return Err(format!(
            "the {width} x {height} preview exceeds 4096 x 4096 pixels; lower preview.pixelsPerCell"
        ));
    }
    let steep = style.cliff_degrees.to_radians().cos();
    let mut pieces = Vec::with_capacity(cells_x * cells_z * 2);
    let mut walls = Vec::new();
    match terrace {
        Some((shape, shares)) => contour(
            shape,
            grid,
            shares,
            |i, j, half, corners| {
                pieces.extend(facet(style, grid, steep, speckle(i, j, half), corners));
            },
            |wall| walls.push(wall),
        ),
        None => {
            let corner = |i: usize, j: usize| {
                [
                    grid.origin[0] + i as f64 * grid.spacing,
                    grid.rows[j][i],
                    grid.origin[1] + j as f64 * grid.spacing,
                ]
            };
            for j in 0..cells_z {
                for i in 0..cells_x {
                    let (a, b, c, d) = (
                        corner(i, j),
                        corner(i + 1, j),
                        corner(i, j + 1),
                        corner(i + 1, j + 1),
                    );
                    // The B-C diagonal splits each cell, as in drawing and
                    // collision.
                    pieces.extend(facet(style, grid, steep, speckle(i, j, 0), [a, b, c]));
                    pieces.extend(facet(style, grid, steep, speckle(i, j, 1), [b, d, c]));
                }
            }
        }
    }

    // Find the piece and the ground's height under each pixel's center.
    let scale = per_cell as f64 / grid.spacing;
    let to_pixels = |p: [f64; 3]| {
        [
            (p[0] - grid.origin[0]) * scale,
            (p[2] - grid.origin[1]) * scale,
        ]
    };
    let mut owner = vec![usize::MAX; width * height];
    let mut heights = vec![0.0; width * height];
    for (index, piece) in pieces.iter().enumerate() {
        let [p, q, r] = piece.corners.map(to_pixels);
        let area = edge(p, q, r);
        if area.abs() < 1e-12 {
            continue;
        }
        let span = |axis: usize, limit: usize| {
            let low = p[axis].min(q[axis]).min(r[axis]);
            let high = p[axis].max(q[axis]).max(r[axis]);
            let first = (low - 0.5).floor().max(0.0) as usize;
            let last = ((high - 0.5).ceil().max(0.0) as usize).min(limit - 1);
            first..=last
        };
        for py in span(1, height) {
            for px in span(0, width) {
                let center = [px as f64 + 0.5, py as f64 + 0.5];
                let w = [
                    edge(q, r, center) / area,
                    edge(r, p, center) / area,
                    edge(p, q, center) / area,
                ];
                let k = py * width + px;
                if w.iter().all(|&w| w >= -1e-9) && owner[k] == usize::MAX {
                    owner[k] = index;
                    heights[k] = (0..3).map(|n| w[n] * piece.corners[n][1]).sum();
                }
            }
        }
    }
    // The pieces cover the map; a pixel that rounding left out takes its
    // neighbor's piece.
    for k in 0..owner.len() {
        if owner[k] == usize::MAX {
            let near = (0..owner.len())
                .map(|offset| (k + owner.len() - offset) % owner.len())
                .find(|&n| owner[n] != usize::MAX)
                .ok_or("the ground has no facets to draw")?;
            owner[k] = owner[near];
            heights[k] = heights[near];
        }
    }

    let light = {
        let l = [-1.0f64, 1.4, -1.0];
        let length = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / length, l[1] / length, l[2] / length]
    };
    let finish = |color: Rgb, n: [f64; 3], y: f64| {
        let lit = n[0] * light[0] + n[1] * light[1] + n[2] * light[2];
        let shade = (0.3 + 0.7 * lit / light[1]).clamp(0.35, 1.2);
        let mut rgb = color.map(|c| f64::from(c) * shade);
        if let Some(level) = water.filter(|level| y < *level) {
            let depth = level - y;
            let t = (depth / 2.5).min(1.0);
            let tint = [
                143.0 + (47.0 - 143.0) * t,
                216.0 + (111.0 - 216.0) * t,
                210.0 + (159.0 - 210.0) * t,
            ];
            let alpha = 0.55 + 0.35 * t;
            for k in 0..3 {
                rgb[k] += (tint[k] - rgb[k]) * alpha;
            }
            if depth < 0.06 {
                rgb = rgb.map(|c| c + (255.0 - c) * 0.5);
            }
        }
        rgb
    };
    let paint = style.paint.as_ref().filter(|_| style.by_pixel());
    let mut colors = Vec::with_capacity(width * height);
    for py in 0..height {
        for px in 0..width {
            let k = py * width + px;
            let piece = &pieces[owner[k]];
            let x = grid.origin[0] + (px as f64 + 0.5) / scale;
            let z = grid.origin[1] + (py as f64 + 0.5) / scale;
            let color = paint
                .filter(|_| piece.paintable)
                .and_then(|paint| painted(paint, grid, x, z))
                .unwrap_or(piece.color);
            colors.push(finish(color, piece.normal, heights[k]));
        }
    }
    // Seen from above, a wall is a line along its top, fainter the lower
    // it stands.
    if let Some((shape, _)) = terrace {
        for wall in &walls {
            let [foot_p, foot_q, top_q, top_p] = wall.corners;
            let tall = (top_p[1] - foot_p[1]).max(top_q[1] - foot_q[1]);
            let alpha = (tall / shape.step).clamp(0.0, 1.0);
            let rgb = finish(wall_color(style, wall), wall.normal, wall.top);
            let (from, to) = (to_pixels(top_p), to_pixels(top_q));
            let steps = (to[0] - from[0])
                .abs()
                .max((to[1] - from[1]).abs())
                .ceil()
                .max(1.0);
            for step in 0..=steps as usize {
                let t = step as f64 / steps;
                let x = (from[0] + (to[0] - from[0]) * t).floor().max(0.0) as usize;
                let y = (from[1] + (to[1] - from[1]) * t).floor().max(0.0) as usize;
                let pixel = &mut colors[y.min(height - 1) * width + x.min(width - 1)];
                for k in 0..3 {
                    pixel[k] += (rgb[k] - pixel[k]) * alpha;
                }
            }
        }
    }
    let pixels: Vec<u8> = colors
        .iter()
        .flat_map(|rgb| rgb.map(|c| c.round().clamp(0.0, 255.0) as u8))
        .collect();
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Default);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&pixels))
            .map_err(|e| e.to_string())?;
    }
    Ok(png_bytes)
}

/// The preview's pixels per cell. With LDtk, the preview fills the LDtk
/// level, so the level's size must be a whole number of pixels per cell.
pub(super) fn pixels_per_cell(
    preview: &Preview,
    cells: [u32; 2],
    ldtk: Option<[u32; 2]>,
) -> Result<usize, String> {
    let Some([width, height]) = ldtk else {
        return Ok(preview.pixels_per_cell.unwrap_or(16).max(1) as usize);
    };
    // Suggest the nearest whole number of pixels per cell.
    let columns = cells[0].max(1);
    let per = preview
        .pixels_per_cell
        .unwrap_or((width + columns / 2) / columns);
    if per == 0 || width != cells[0] * per || height != cells[1] * per {
        let per = per.max(1);
        return Err(format!(
            "the preview fills the LDtk level, which is {width} x {height} pixels; for the {} x {} grid at {per} pixels per cell, set the level to {} x {} pixels",
            cells[0],
            cells[1],
            cells[0] * per,
            cells[1] * per
        ));
    }
    Ok(per as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAND: Rgb = [230, 204, 153];
    const GRASS: Rgb = [102, 179, 77];
    const ROCK: Rgb = [128, 128, 128];
    const SNOW: Rgb = [255, 255, 255];
    const TRAIL: Rgb = [204, 153, 102];

    fn band(top: f64, color: Rgb, cliff: Option<Rgb>) -> CheckedBand {
        CheckedBand {
            top,
            color,
            cliff,
            speckle: None,
        }
    }

    fn style(cliff_degrees: f64, paint: Option<Paint>) -> Checked {
        Checked {
            bands: vec![
                band(1.0, SAND, None),
                band(4.0, GRASS, Some(ROCK)),
                band(f64::INFINITY, SNOW, None),
            ],
            cliff_degrees,
            paint,
            paint_edges: None,
        }
    }

    /// Paint `columns` pixels wide and one tall, opaque where `opaque` says.
    fn trail(opaque: &[bool]) -> Paint {
        let rgba = opaque
            .iter()
            .flat_map(|&on| {
                if on {
                    [TRAIL[0], TRAIL[1], TRAIL[2], 255]
                } else {
                    [0, 0, 0, 0]
                }
            })
            .collect();
        Paint {
            path: None,
            image: Image {
                width: opaque.len(),
                height: 1,
                rgba,
            },
        }
    }

    fn decode(bytes: Vec<u8>) -> ((u32, u32), Vec<u8>) {
        let mut reader = png::Decoder::new(bytes.as_slice()).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).unwrap();
        ((info.width, info.height), pixels)
    }

    fn colors(style: &Checked, grid: &Grid) -> Vec<Rgb> {
        let steep = style.cliff_degrees.to_radians().cos();
        let corner = |i: usize, j: usize| [i as f64, grid.rows[j][i], j as f64];
        let mut out = Vec::new();
        for j in 0..grid.cells[1] {
            for i in 0..grid.cells[0] {
                let (a, b, c, d) = (
                    corner(i, j),
                    corner(i + 1, j),
                    corner(i, j + 1),
                    corner(i + 1, j + 1),
                );
                let roll = |half| speckle(i, j, half);
                out.push(facet(style, grid, steep, roll(0), [a, b, c]).unwrap().color);
                out.push(facet(style, grid, steep, roll(1), [b, d, c]).unwrap().color);
            }
        }
        out
    }

    // The same strip and expectations as groundMesh's runtime fixture, so the
    // preview and the game color each facet alike.
    #[test]
    fn facets_take_the_colors_ground_mesh_gives_them() {
        let rows = vec![vec![0.0, 0.0, 0.0, 5.0], vec![0.0, 0.0, 2.0, 5.0]];
        let grid = Grid {
            cells: [3, 1],
            origin: [0.0, 0.0],
            spacing: 1.0,
            rows: &rows,
        };
        assert_eq!(
            colors(&style(45.0, None), &grid),
            [SAND, SAND, SAND, SAND, ROCK, SNOW]
        );
        assert_eq!(colors(&style(1.5f64.to_degrees(), None), &grid)[4], GRASS);
        let mut by_facet = style(45.0, Some(trail(&[true, false, true])));
        by_facet.paint_edges = Some("facet");
        assert_eq!(
            colors(&by_facet, &grid),
            [TRAIL, TRAIL, SAND, SAND, ROCK, TRAIL]
        );
        // By pixel, paint draws over the facets instead of recoloring them.
        by_facet.paint_edges = None;
        assert_eq!(
            colors(&by_facet, &grid),
            [SAND, SAND, SAND, SAND, ROCK, SNOW]
        );
    }

    // By pixel, the preview paints the quarter of a cell under one opaque
    // pixel of four, where by facet the cell's facets take the clear pixels
    // under their centers.
    #[test]
    fn the_preview_draws_paint_pixel_by_pixel() {
        let land = vec![vec![2.0; 2]; 2];
        let grid = Grid {
            cells: [1, 1],
            origin: [0.0, 0.0],
            spacing: 1.0,
            rows: &land,
        };
        let mut painted = style(45.0, Some(trail(&[true, false, false, false])));
        let (_, pixels) = decode(preview(&painted, &grid, None, None, 8).unwrap());
        let row: Vec<&[u8]> = pixels.chunks(3).take(8).collect();
        assert!(row[..2].iter().all(|p| *p == TRAIL), "{row:?}");
        assert!(row[2..].iter().all(|p| *p == GRASS), "{row:?}");
        painted.paint_edges = Some("facet");
        let (_, pixels) = decode(preview(&painted, &grid, None, None, 8).unwrap());
        assert!(pixels.chunks(3).all(|p| p == GRASS), "{pixels:?}");
    }

    // Terraced ground shows flat shelves with a line along the top of each
    // wall, here on the halfway lines at x = -2 and x = 2.
    #[test]
    fn the_preview_draws_terrace_walls() {
        let rows: Vec<Vec<f64>> = (0..2).map(|_| (0..9).map(f64::from).collect()).collect();
        let grid = Grid {
            cells: [8, 1],
            origin: [-4.0, -1.0],
            spacing: 1.0,
            rows: &rows,
        };
        let shape = Shape {
            step: 4.0,
            hardness: 1.0,
            base: 0.0,
        };
        let (vertical, graded) = (vec![1.0; 18], vec![0.0; 18]);
        let grass = Checked {
            bands: vec![band(f64::INFINITY, GRASS, None)],
            cliff_degrees: 45.0,
            paint: None,
            paint_edges: None,
        };
        let terrace = Some((&shape, [vertical.as_slice(), graded.as_slice()]));
        let ((width, _), pixels) = decode(preview(&grass, &grid, terrace, None, 2).unwrap());
        assert_eq!(width, 16);
        let row: Vec<&[u8]> = pixels.chunks(3).take(16).collect();
        let walls: Vec<usize> = (0..16).filter(|&x| row[x] != GRASS).collect();
        assert_eq!(walls, [4, 12], "{row:?}");
    }

    #[test]
    fn speckle_recolors_its_share_repeatably() {
        let rows = vec![vec![2.0; 41]; 41];
        let grid = Grid {
            cells: [40, 40],
            origin: [0.0, 0.0],
            spacing: 1.0,
            rows: &rows,
        };
        let speckled = Checked {
            bands: vec![CheckedBand {
                top: f64::INFINITY,
                color: GRASS,
                cliff: None,
                speckle: Some((ROCK, 0.35)),
            }],
            cliff_degrees: 45.0,
            paint: None,
            paint_edges: None,
        };
        let once = colors(&speckled, &grid);
        assert_eq!(once, colors(&speckled, &grid));
        let share = once.iter().filter(|c| **c == ROCK).count() as f64 / once.len() as f64;
        assert!((share - 0.35).abs() < 0.04, "{share}");
    }

    #[test]
    fn the_preview_shades_land_and_tints_water() {
        let land = vec![vec![2.0; 3]; 2];
        let grid = Grid {
            cells: [2, 1],
            origin: [0.0, 0.0],
            spacing: 1.0,
            rows: &land,
        };
        let (size, pixels) =
            decode(preview(&style(45.0, None), &grid, None, Some(0.0), 4).unwrap());
        assert_eq!(size, (8, 4));
        // Flat ground facing straight up keeps its band's color.
        assert!(pixels.chunks(3).all(|p| p == GRASS), "{pixels:?}");
        let sea = vec![vec![-1.0; 3]; 2];
        let grid = Grid { rows: &sea, ..grid };
        let (_, pixels) = decode(preview(&style(45.0, None), &grid, None, Some(0.0), 4).unwrap());
        assert!(
            pixels.chunks(3).all(|p| p[2] > p[0]),
            "water tints the seabed blue"
        );
    }

    #[test]
    fn the_preview_fills_the_ldtk_level_or_names_its_size() {
        let preview = Preview::default();
        assert_eq!(pixels_per_cell(&preview, [44, 44], None), Ok(16));
        assert_eq!(
            pixels_per_cell(&preview, [44, 44], Some([704, 704])),
            Ok(16)
        );
        let err = pixels_per_cell(&preview, [44, 44], Some([700, 704])).unwrap_err();
        assert!(err.contains("set the level to 704 x 704 pixels"), "{err}");
        let fixed = Preview {
            pixels_per_cell: Some(8),
        };
        let err = pixels_per_cell(&fixed, [44, 44], Some([704, 704])).unwrap_err();
        assert!(
            err.contains("at 8 pixels per cell, set the level to 352 x 352 pixels"),
            "{err}"
        );
    }
}
