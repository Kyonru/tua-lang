//! A level's terraces: the manifest's `terrace` block, the hardness of each
//! grid corner from a PNG or an LDtk IntGrid layer, and the contour pieces
//! and walls that `Scene3D.groundMesh` draws, so the preview shows the same
//! shelves as the game. The rules follow `tuascene3d_heightfield.lua`.
use super::ground::Grid;
use super::paint::{decode_heights, resolve, HeightImage};
use super::Extra;
use serde::Deserialize;
use serde_json::Value;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Terrace {
    step: f64,
    hardness: f64,
    base: Option<f64>,
    detail: Option<f64>,
    hardness_map: Option<String>,
}

/// A hardness painted on an LDtk IntGrid cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Hardness {
    Value(f64),
    /// The terrace's own hardness, which shapes its ramps.
    Ramp,
}

impl Hardness {
    /// A mapped IntGrid value: a hardness from 0 to 1, or "slope", "ramp"
    /// or "wall".
    pub(super) fn parse(value: &Value) -> Option<Self> {
        match value {
            Value::String(name) => match name.as_str() {
                "slope" => Some(Self::Value(0.0)),
                "ramp" => Some(Self::Ramp),
                "wall" => Some(Self::Value(1.0)),
                _ => None,
            },
            _ => value
                .as_f64()
                .filter(|k| (0.0..=1.0).contains(k))
                .map(Self::Value),
        }
    }
}

/// An LDtk IntGrid layer's cells, row by row, each with its hardness, or
/// None for the terrace's own; and how many cells were painted.
pub(super) struct Painted {
    pub(super) cells: Vec<Option<Hardness>>,
    pub(super) count: usize,
    pub(super) source: String,
}

/// The shelves: `step` apart above `base`, joined by ramps of `hardness`.
#[derive(Clone, Copy)]
pub(super) struct Shape {
    pub(super) step: f64,
    pub(super) hardness: f64,
    pub(super) base: f64,
}

pub(super) struct Checked {
    pub(super) shape: Shape,
    detail: u32,
    /// Each grid corner's hardness, row by row, when a map gives it.
    corners: Option<Vec<f64>>,
    /// Where the map came from, for the report.
    map_source: Option<String>,
}

/// An 8-bit grayscale PNG.
fn gray_png(width: usize, height: usize, levels: &[u8]) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width as u32, height as u32);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(levels))
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Each corner's hardness: the average of the cells around it, where a cell
/// without one counts as the terrace's own hardness. The levels are rounded
/// to the 8 bits the game reads back.
fn corner_levels(cells: &[Option<Hardness>], [columns, rows]: [usize; 2], ramp: f64) -> Vec<u8> {
    let (width, height) = (columns - 1, rows - 1);
    let value = |cell: Option<Hardness>| match cell {
        Some(Hardness::Value(k)) => k,
        Some(Hardness::Ramp) | None => ramp,
    };
    let mut levels = Vec::with_capacity(columns * rows);
    for j in 0..rows {
        for i in 0..columns {
            let (mut sum, mut count) = (0.0, 0.0);
            for cj in [j.checked_sub(1), Some(j).filter(|&j| j < height)] {
                for ci in [i.checked_sub(1), Some(i).filter(|&i| i < width)] {
                    if let (Some(ci), Some(cj)) = (ci, cj) {
                        sum += value(cells[cj * width + ci]);
                        count += 1.0;
                    }
                }
            }
            levels.push((sum / count * 255.0).round() as u8);
        }
    }
    levels
}

impl Terrace {
    /// Check the terrace as `Scene3D.heightmap` would, and find each
    /// corner's hardness. Returns the hardness PNG to write beside the
    /// module, if there is one.
    pub(super) fn check(
        self,
        image: Option<&HeightImage>,
        painted: Option<Painted>,
        root: &Path,
        inputs: &[PathBuf],
    ) -> Result<(Checked, Option<Extra>), String> {
        let image = image.ok_or("terrace needs a PNG heightMap")?;
        if !(self.step.is_finite() && self.step > 0.0) {
            return Err("terrace.step must be finite and positive".into());
        }
        if !(0.0..=1.0).contains(&self.hardness) {
            return Err("terrace.hardness must be from 0 to 1".into());
        }
        let base = self.base.unwrap_or(image.min);
        if !base.is_finite() {
            return Err("terrace.base must be finite".into());
        }
        let detail = self.detail.unwrap_or(4.0);
        if !((1.0..=16.0).contains(&detail) && detail.fract() == 0.0) {
            return Err("terrace.detail must be a whole number from 1 to 16".into());
        }
        let size = [image.rows[0].len(), image.rows.len()];
        let (corners, map_source, extra) = match (self.hardness_map, painted) {
            (Some(_), Some(_)) => {
                return Err(
                    "choose one source of terrace hardness: terrace.hardnessMap or ldtk.terrace"
                        .into(),
                )
            }
            (Some(source), None) => {
                let path = resolve(root, &source, inputs)?;
                let (width, height, bits, red) =
                    decode_heights(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                if [width, height] != size {
                    return Err(format!(
                        "terrace.hardnessMap must be {} x {} pixels, the size of the heightMap, not {width} x {height}",
                        size[0], size[1]
                    ));
                }
                let top = if bits == 16 { 65535.0 } else { 255.0 };
                let corners = red.iter().map(|&v| f64::from(v) / top).collect();
                (Some(corners), Some(source), Some(Extra::Copy(path)))
            }
            (None, Some(painted)) => {
                let levels = corner_levels(&painted.cells, size, self.hardness);
                let source = format!(
                    "{}, {} of {} cells painted",
                    painted.source,
                    painted.count,
                    painted.cells.len()
                );
                let corners = levels.iter().map(|&l| f64::from(l) / 255.0).collect();
                let png = gray_png(size[0], size[1], &levels)?;
                (Some(corners), Some(source), Some(Extra::Bytes(png)))
            }
            (None, None) => (None, None, None),
        };
        let shape = Shape {
            step: self.step,
            hardness: self.hardness,
            base,
        };
        let checked = Checked {
            shape,
            detail: detail as u32,
            corners,
            map_source,
        };
        Ok((checked, extra))
    }
}

/// The vertical and graded shares of a corner of hardness `k`, for terraces
/// whose ramps have hardness `ramps`.
pub(super) fn shares(k: f64, ramps: f64) -> (f64, f64) {
    if ramps >= 1.0 || ramps <= 0.0 {
        return (k, 0.0);
    }
    if k <= ramps {
        return (0.0, k / ramps);
    }
    let vertical = (k - ramps) / (1.0 - ramps);
    (vertical, 1.0 - vertical)
}

impl Checked {
    pub(super) fn describe(&self, report: &mut String) {
        let Shape {
            step,
            hardness,
            base,
        } = self.shape;
        writeln!(
            report,
            "terrace: step {step} above {base}, hardness {hardness}, detail {}",
            self.detail
        )
        .unwrap();
        if let Some(source) = &self.map_source {
            writeln!(report, "terrace hardness: {source}").unwrap();
        }
    }

    /// Each corner's vertical and graded shares, or None when no corner has
    /// any and the ground keeps its painted slopes.
    pub(super) fn shares(&self, count: usize) -> Option<(Vec<f64>, Vec<f64>)> {
        let ramps = self.shape.hardness;
        let (vertical, graded): (Vec<f64>, Vec<f64>) = (0..count)
            .map(|i| {
                let k = self.corners.as_ref().map_or(ramps, |corners| corners[i]);
                shares(k, ramps)
            })
            .unzip();
        let shaped = vertical.iter().chain(&graded).any(|&share| share > 0.0);
        shaped.then_some((vertical, graded))
    }

    /// The terrace as a Lua table that `Scene3D.heightmap` accepts.
    pub(super) fn write_module(&self, module: &mut String) {
        let Shape {
            step,
            hardness,
            base,
        } = self.shape;
        module.push_str(
            "local terrace: { step: number, hardness: number, base: number, detail: number, hardnessMap: any } = {\n",
        );
        writeln!(
            module,
            "  step = {step},\n  hardness = {hardness},\n  base = {base},\n  detail = {},",
            self.detail
        )
        .unwrap();
        if self.map_source.is_some() {
            module.push_str("  hardnessMap = here .. \"/hardness.png\",\n");
        }
        module.push_str("}\n");
    }
}

impl Shape {
    fn index(&self, h: f64) -> i64 {
        ((h - self.base) / self.step + 0.5).floor() as i64
    }

    /// The nearest shelf. Ground at or below `base` keeps its painted slope.
    fn shelf(&self, h: f64) -> f64 {
        if h <= self.base {
            h
        } else {
            self.base + self.index(h) as f64 * self.step
        }
    }

    /// The height of ramps of the terrace's hardness.
    fn ramped(&self, y: f64) -> f64 {
        if y <= self.base {
            return y;
        }
        let t = (y - self.base) / self.step;
        let shelf = t.floor();
        let within = t - shelf;
        let width = 1.0 - self.hardness;
        let rise = if width <= 0.0 {
            if within < 0.5 {
                0.0
            } else {
                1.0
            }
        } else {
            ((within - 0.5) / width + 0.5).clamp(0.0, 1.0)
        };
        self.base + (shelf + rise) * self.step
    }

    /// A point's height on `shelf`, from its painted height and shares.
    fn mixed(&self, h: f64, vertical: f64, graded: f64, shelf: f64) -> f64 {
        let mut y = h;
        if vertical > 0.0 && h > self.base {
            y += vertical * (shelf - h);
        }
        if graded > 0.0 {
            y += graded * (self.ramped(h) - h);
        }
        y
    }
}

/// A corner of a piece: its position, painted height and shares.
#[derive(Clone, Copy)]
struct Corner {
    x: f64,
    z: f64,
    h: f64,
    v: f64,
    g: f64,
}

fn lerp(p: Corner, q: Corner, t: f64, h: f64) -> Corner {
    Corner {
        x: p.x + (q.x - p.x) * t,
        z: p.z + (q.z - p.z) * t,
        h,
        v: p.v + (q.v - p.v) * t,
        g: p.g + (q.g - p.g) * t,
    }
}

/// The part of a convex polygon where sign * (h - limit) >= 0.
fn clip(polygon: &[Corner], limit: f64, sign: f64) -> Vec<Corner> {
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (index, &p) in polygon.iter().enumerate() {
        let q = polygon[(index + 1) % polygon.len()];
        let (dp, dq) = (sign * (p.h - limit), sign * (q.h - limit));
        if dp >= 0.0 {
            out.push(p);
        }
        if (dp >= 0.0) != (dq >= 0.0) {
            out.push(lerp(p, q, dp / (dp - dq), limit));
        }
    }
    out
}

/// A wall on a halfway line between shelves, as `groundMesh` draws it.
pub(super) struct Wall {
    /// The height of the shelf above it, and that shelf's number.
    pub(super) top: f64,
    pub(super) shelf: i64,
    /// The horizontal unit normal, facing downhill.
    pub(super) normal: [f64; 3],
    /// Foot and top corners: foot p, foot q, top q, top p.
    pub(super) corners: [[f64; 3]; 4],
}

/// Cut each painted triangle at the halfway lines between shelves and where
/// ramps start and stop, as `groundMesh` does. `facet` receives each piece's
/// triangles with the cell, and the half that numbers its speckle roll;
/// `wall` receives each wall.
pub(super) fn contour(
    shape: &Shape,
    grid: &Grid,
    [vertical, graded]: [&[f64]; 2],
    mut facet: impl FnMut(usize, usize, i64, [[f64; 3]; 3]),
    mut wall: impl FnMut(Wall),
) {
    let Shape {
        step,
        hardness,
        base,
    } = *shape;
    let offsets: &[f64] = if hardness > 0.0 && hardness < 1.0 {
        let ramp = (1.0 - hardness) / 2.0;
        &[-0.5 - ramp, -0.5, -0.5 + ramp]
    } else {
        &[-0.5]
    };
    let mut triangle = |i: usize, j: usize, half: i64, corners: [Corner; 3]| {
        let [a, b, c] = corners;
        let low = a.h.min(b.h).min(c.h);
        let high = a.h.max(b.h).max(c.h);
        let mut cuts = Vec::new();
        if low < base && base < high {
            cuts.push(base);
        }
        if high > base {
            for k in shape.index(low.max(base)).max(0)..=shape.index(high) + 1 {
                for offset in offsets {
                    let line = base + (k as f64 + offset) * step;
                    if line > base && low < line && line < high {
                        cuts.push(line);
                    }
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        let mut bottom = f64::NEG_INFINITY;
        for index in 0..=cuts.len() {
            let top = cuts.get(index).copied().unwrap_or(f64::INFINITY);
            if top <= bottom {
                continue;
            }
            let mut piece = corners.to_vec();
            if bottom > f64::NEG_INFINITY {
                piece = clip(&piece, bottom, 1.0);
            }
            if top < f64::INFINITY {
                piece = clip(&piece, top, -1.0);
            }
            let middle = (bottom.max(low) + top.min(high)) / 2.0;
            let number = (shape.index(middle) + 1).max(0);
            let shelf = shape.shelf(middle);
            if piece.len() >= 3 {
                let points: Vec<[f64; 3]> = piece
                    .iter()
                    .map(|p| [p.x, shape.mixed(p.h, p.v, p.g, shelf), p.z])
                    .collect();
                for index in 1..points.len() - 1 {
                    facet(
                        i,
                        j,
                        half + 2 * number,
                        [points[0], points[index], points[index + 1]],
                    );
                }
            }
            bottom = top;
        }

        if high <= base || a.v.max(b.v).max(c.v) <= 0.01 {
            return;
        }
        // Walls face downhill, along the painted slope.
        let (ux, uh, uz) = (b.x - a.x, b.h - a.h, b.z - a.z);
        let (vx, vh, vz) = (c.x - a.x, c.h - a.h, c.z - a.z);
        let (mut nx, ny, mut nz) = (uh * vz - uz * vh, uz * vx - ux * vz, ux * vh - uh * vx);
        if ny < 0.0 {
            (nx, nz) = (-nx, -nz);
        }
        let flat = nx.hypot(nz);
        if flat < 1e-12 {
            return;
        }
        let normal = [nx / flat, 0.0, nz / flat];
        // A corner on a halfway line counts as above it, so a line through
        // corners puts its wall on exactly one of the triangles there.
        for k in shape.index(low.max(base)).max(0) + 1..=shape.index(high) {
            let line = base + (k as f64 - 0.5) * step;
            if !(low < line && line <= high) {
                continue;
            }
            let mut ends = Vec::with_capacity(2);
            for index in 0..3 {
                let (p, q) = (corners[index], corners[(index + 1) % 3]);
                if (p.h < line) != (q.h < line) {
                    ends.push(lerp(p, q, (line - p.h) / (q.h - p.h), line));
                }
            }
            let [p, q] = ends[..] else {
                continue;
            };
            if p.v.max(q.v) > 0.01 && (p.x - q.x).abs() + (p.z - q.z).abs() > 1e-9 {
                let (upper, lower) = (base + k as f64 * step, base + (k - 1) as f64 * step);
                let at = |c: Corner, shelf: f64| [c.x, shape.mixed(line, c.v, c.g, shelf), c.z];
                wall(Wall {
                    top: upper,
                    shelf: k,
                    normal,
                    corners: [at(p, lower), at(q, lower), at(q, upper), at(p, upper)],
                });
            }
        }
    };
    let [cells_x, cells_z] = grid.cells;
    let columns = cells_x + 1;
    for j in 0..cells_z {
        for i in 0..cells_x {
            let corner = |di: usize, dj: usize| {
                let index = (j + dj) * columns + i + di;
                Corner {
                    x: grid.origin[0] + (i + di) as f64 * grid.spacing,
                    z: grid.origin[1] + (j + dj) as f64 * grid.spacing,
                    h: grid.rows[j + dj][i + di],
                    v: vertical[index],
                    g: graded[index],
                }
            };
            let (c00, c10, c01, c11) = (corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
            // The same B-C diagonal as the collider.
            triangle(i, j, 0, [c00, c10, c01]);
            triangle(i, j, 1, [c10, c11, c01]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAMP: Shape = Shape {
        step: 4.0,
        hardness: 0.5,
        base: 0.0,
    };

    // The same expectations as the runtime fixture's ramp raster, where the
    // painted height rises one unit per pixel.
    #[test]
    fn shelves_match_the_runtime_at_the_pixels() {
        let walls = Shape {
            hardness: 1.0,
            ..RAMP
        };
        let at = |shape: &Shape, k: f64, h: f64| {
            let (v, g) = shares(k, shape.hardness);
            shape.mixed(h, v, g, shape.shelf(h))
        };
        let stepped: Vec<f64> = (0..9).map(|h| at(&walls, 1.0, f64::from(h))).collect();
        assert_eq!(stepped, [0., 0., 4., 4., 4., 4., 8., 8., 8.]);
        let ramped: Vec<f64> = (0..9).map(|h| at(&RAMP, 0.5, f64::from(h))).collect();
        assert_eq!(ramped, [0., 0., 2., 4., 4., 4., 6., 8., 8.]);
        let painted: Vec<f64> = (0..9).map(|h| at(&RAMP, 0.0, f64::from(h))).collect();
        assert_eq!(painted, [0., 1., 2., 3., 4., 5., 6., 7., 8.]);
        assert_eq!(shares(0.75, 0.5), (0.5, 0.5));
        assert_eq!(shares(0.25, 0.5), (0.0, 0.5));
        assert_eq!(shares(0.3, 1.0), (0.3, 0.0));
    }

    #[test]
    fn walls_stand_on_the_halfway_lines() {
        let rows: Vec<Vec<f64>> = (0..2).map(|_| (0..9).map(f64::from).collect()).collect();
        let grid = Grid {
            cells: [8, 1],
            origin: [-4.0, -1.0],
            spacing: 1.0,
            rows: &rows,
        };
        let shape = Shape {
            hardness: 1.0,
            ..RAMP
        };
        let ones = vec![1.0; 18];
        let zeros = vec![0.0; 18];
        let mut flat = true;
        let mut walls = Vec::new();
        contour(
            &shape,
            &grid,
            [&ones, &zeros],
            |_, _, _, [a, b, c]| flat &= a[1] == b[1] && b[1] == c[1],
            |wall| walls.push(wall),
        );
        assert!(flat, "with hardness 1 every shelf is flat");
        let spans: Vec<_> = walls
            .iter()
            .map(|w| (w.corners[0][0], w.corners[0][1], w.corners[3][1], w.normal))
            .collect();
        assert!(spans.iter().all(|s| s.3 == [-1.0, 0.0, 0.0]), "{spans:?}");
        let mut feet: Vec<_> = spans.iter().map(|s| (s.0, s.1, s.2)).collect();
        feet.sort_by(|a, b| a.partial_cmp(b).unwrap());
        feet.dedup();
        assert_eq!(feet, [(-2.0, 0.0, 4.0), (2.0, 4.0, 8.0)]);
        assert_eq!(walls.len(), 2, "one per halfway line in this one-row grid");
    }

    #[test]
    fn corners_average_the_cells_around_them() {
        use serde_json::json;
        // Two by one cells: a wall cell and an unpainted one.
        let cells = [Some(Hardness::Value(1.0)), None];
        let levels = corner_levels(&cells, [3, 2], 0.6);
        let expected = (0.8f64 * 255.0).round() as u8;
        assert_eq!(levels, [255, expected, 153, 255, expected, 153]);
        assert_eq!(
            corner_levels(&[Some(Hardness::Ramp)], [2, 2], 0.6),
            [153; 4]
        );
        let wall = Hardness::parse(&json!("wall"));
        assert_eq!(wall, Some(Hardness::Value(1.0)));
        assert_eq!(Hardness::parse(&json!(0.25)), Some(Hardness::Value(0.25)));
        assert_eq!(Hardness::parse(&json!(1.5)), None);
        assert_eq!(Hardness::parse(&json!("cliff")), None);
    }
}
