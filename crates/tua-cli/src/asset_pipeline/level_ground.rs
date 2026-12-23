//! The ground's colors and the top-down preview of a level.
//!
//! A manifest's `ground` style follows `Scene3D.groundMesh`: height bands,
//! cliff colors on steep facets, a painted image and a speckle. The bake
//! writes it into the generated module for the game, and draws the preview
//! with the same rules, so the preview colors each facet as the game does.
use super::paint::resolve;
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

struct Paint {
    path: PathBuf,
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

pub(super) struct Checked {
    bands: Vec<CheckedBand>,
    cliff_degrees: f64,
    paint: Option<Paint>,
}

fn rgb(value: &str, name: &str) -> Result<Rgb, String> {
    value
        .strip_prefix('#')
        .filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|s| u32::from_str_radix(s, 16).ok())
        .map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8])
        .ok_or_else(|| format!("{name} must be a color like \"#8FC966\", got {value:?}"))
}

fn decode_paint(path: &Path) -> Result<(usize, usize, Vec<u8>), String> {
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
        let paint = match self.paint {
            Some(source) => {
                let path = resolve(root, &source, inputs)?;
                let (width, height, rgba) =
                    decode_paint(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                Some(Paint {
                    path,
                    width,
                    height,
                    rgba,
                })
            }
            None => None,
        };
        Ok(Checked {
            bands,
            cliff_degrees,
            paint,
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
        }
    }

    pub(super) fn paint_path(&self) -> Option<&Path> {
        self.paint.as_ref().map(|p| p.path.as_path())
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
            "local ground: { bands: { GroundBand }, cliffAngle: number?, paint: any } = {\n  bands = {\n",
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

/// One facet's color and upward unit normal, by `groundMesh`'s rules.
fn facet(
    style: &Checked,
    grid: &Grid,
    steep: f64,
    (i, j, half): (usize, usize, i64),
    [a, b, c]: [[f64; 3]; 3],
) -> (Rgb, [f64; 3]) {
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
    if n[1] < 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    let n = [n[0] / length, n[1] / length, n[2] / length];
    let mx = (a[0] + b[0] + c[0]) / 3.0;
    let my = (a[1] + b[1] + c[1]) / 3.0;
    let mz = (a[2] + b[2] + c[2]) / 3.0;
    let band = style
        .bands
        .iter()
        .find(|band| my < band.top)
        .unwrap_or_else(|| style.bands.last().unwrap());
    if let Some(cliff) = band.cliff.filter(|_| n[1] < steep) {
        return (cliff, n);
    }
    if let Some(paint) = &style.paint {
        let span = [
            grid.cells[0] as f64 * grid.spacing,
            grid.cells[1] as f64 * grid.spacing,
        ];
        let column = ((((mx - grid.origin[0]) / span[0]) * paint.width as f64).floor() as usize)
            .min(paint.width - 1);
        let row = ((((mz - grid.origin[1]) / span[1]) * paint.height as f64).floor() as usize)
            .min(paint.height - 1);
        let p = &paint.rgba[(row * paint.width + column) * 4..][..4];
        // `groundMesh` takes a painted pixel with alpha of at least one half.
        if p[3] >= 128 {
            return ([p[0], p[1], p[2]], n);
        }
    }
    if let Some((color, share)) = band.speckle {
        if speckle(i, j, half) < share {
            return (color, n);
        }
    }
    (band.color, n)
}

/// Draw the ground from above at `per_cell` pixels a cell: each facet in its
/// color, shaded by a light from the upper left, under water tinted by depth.
pub(super) fn preview(
    style: &Checked,
    grid: &Grid,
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
    let corner = |i: usize, j: usize| {
        [
            grid.origin[0] + i as f64 * grid.spacing,
            grid.rows[j][i],
            grid.origin[1] + j as f64 * grid.spacing,
        ]
    };
    let mut facets = Vec::with_capacity(cells_x * cells_z * 2);
    for j in 0..cells_z {
        for i in 0..cells_x {
            let (a, b, c, d) = (
                corner(i, j),
                corner(i + 1, j),
                corner(i, j + 1),
                corner(i + 1, j + 1),
            );
            facets.push(facet(style, grid, steep, (i, j, 0), [a, b, c]));
            facets.push(facet(style, grid, steep, (i, j, 1), [b, d, c]));
        }
    }
    let light = {
        let l = [-1.0f64, 1.4, -1.0];
        let length = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / length, l[1] / length, l[2] / length]
    };
    let mut pixels = Vec::with_capacity(width * height * 3);
    for py in 0..height {
        for px in 0..width {
            let u = (px as f64 + 0.5) / per_cell as f64;
            let v = (py as f64 + 0.5) / per_cell as f64;
            let (i, j) = (u as usize, v as usize);
            let (fx, fz) = (u - i as f64, v - j as f64);
            let rows = grid.rows;
            let (y00, y10, y01, y11) = (
                rows[j][i],
                rows[j][i + 1],
                rows[j + 1][i],
                rows[j + 1][i + 1],
            );
            // The B-C diagonal splits each cell, as in drawing and collision.
            let (half, y) = if fx + fz < 1.0 {
                (0, y00 + (y10 - y00) * fx + (y01 - y00) * fz)
            } else {
                (1, y11 + (y01 - y11) * (1.0 - fx) + (y10 - y11) * (1.0 - fz))
            };
            let (color, n) = facets[(j * cells_x + i) * 2 + half];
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
            pixels.extend(rgb.map(|c| c.round().clamp(0.0, 255.0) as u8));
        }
    }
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
        }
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
                out.push(facet(style, grid, steep, (i, j, 0), [a, b, c]).0);
                out.push(facet(style, grid, steep, (i, j, 1), [b, d, c]).0);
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
        let mut rgba = Vec::new();
        for column in 0..3 {
            rgba.extend(if column == 1 {
                [0, 0, 0, 0]
            } else {
                [TRAIL[0], TRAIL[1], TRAIL[2], 255]
            });
        }
        let paint = Paint {
            path: PathBuf::new(),
            width: 3,
            height: 1,
            rgba,
        };
        assert_eq!(
            colors(&style(45.0, Some(paint)), &grid),
            [TRAIL, TRAIL, SAND, SAND, ROCK, TRAIL]
        );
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
        };
        let once = colors(&speckled, &grid);
        assert_eq!(once, colors(&speckled, &grid));
        let share = once.iter().filter(|c| **c == ROCK).count() as f64 / once.len() as f64;
        assert!((share - 0.35).abs() < 0.04, "{share}");
    }

    #[test]
    fn the_preview_shades_land_and_tints_water() {
        let decode = |bytes: Vec<u8>| {
            let mut reader = png::Decoder::new(bytes.as_slice()).read_info().unwrap();
            let mut pixels = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut pixels).unwrap();
            ((info.width, info.height), pixels)
        };
        let land = vec![vec![2.0; 3]; 2];
        let grid = Grid {
            cells: [2, 1],
            origin: [0.0, 0.0],
            spacing: 1.0,
            rows: &land,
        };
        let (size, pixels) = decode(preview(&style(45.0, None), &grid, Some(0.0), 4).unwrap());
        assert_eq!(size, (8, 4));
        // Flat ground facing straight up keeps its band's color.
        assert!(pixels.chunks(3).all(|p| p == GRASS), "{pixels:?}");
        let sea = vec![vec![-1.0; 3]; 2];
        let grid = Grid { rows: &sea, ..grid };
        let (_, pixels) = decode(preview(&style(45.0, None), &grid, Some(0.0), 4).unwrap());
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
