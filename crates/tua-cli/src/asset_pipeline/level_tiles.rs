//! Draw the tiles of LDtk layers into the ground's texture.
//!
//! LDtk saves every tile it shows: the tiles placed by hand in a Tiles
//! layer's `gridTiles`, and the tiles its rules lay in an IntGrid or Auto
//! layer's `autoLayerTiles`. Each tile names its corner in the level, its
//! square in a tileset image, its flips and its opacity, so drawing them in
//! LDtk's order gives the picture LDtk shows.
use serde::Deserialize;

/// A tile as LDtk saves it, with the fields a picture needs.
#[derive(Deserialize)]
pub(super) struct Tile {
    /// Upper-left corner in the layer, in pixels.
    px: [i64; 2],
    /// Upper-left corner in the tileset image, in pixels.
    src: [i64; 2],
    /// Bit 1 mirrors the tile across X, bit 2 across Y.
    f: u8,
    /// Opacity from 0 to 1. LDtk writes it for rule tiles only.
    #[serde(default = "opaque")]
    a: f64,
}

fn opaque() -> f64 {
    1.0
}

/// An RGBA image with straight alpha, 8 bits per channel.
#[derive(Debug)]
pub(super) struct Image {
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) rgba: Vec<u8>,
}

impl Image {
    pub(super) fn png(&self) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, self.width as u32, self.height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&self.rgba))
            .map_err(|e| e.to_string())?;
        Ok(bytes)
    }
}

/// The level's pixels, with premultiplied colors so layers stack without
/// rounding between them.
pub(super) struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
}

impl Canvas {
    pub(super) fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            pixels: vec![[0.0; 4]; width * height],
        }
    }

    /// Draw `tiles`, each `size` pixels square, from `sheet`, moved by
    /// `offset`. Pixels outside the level are left out, as LDtk leaves them.
    pub(super) fn draw(
        &mut self,
        sheet: &Image,
        size: usize,
        offset: [i64; 2],
        tiles: &[Tile],
    ) -> Result<(), String> {
        for tile in tiles {
            let [sx, sy] = tile.src;
            let inside = |start: i64, extent: usize| {
                usize::try_from(start).ok().filter(|&s| s + size <= extent)
            };
            let (Some(sx), Some(sy)) = (inside(sx, sheet.width), inside(sy, sheet.height)) else {
                return Err(format!(
                    "the tile at {}, {} reads a {size}-pixel square at {sx}, {sy}, outside the {} x {} tileset image",
                    tile.px[0], tile.px[1], sheet.width, sheet.height
                ));
            };
            if !(0.0..=1.0).contains(&tile.a) {
                return Err(format!(
                    "the tile at {}, {} has opacity {}, outside 0 to 1",
                    tile.px[0], tile.px[1], tile.a
                ));
            }
            let alpha = tile.a as f32;
            for y in 0..size {
                let Some(dy) = place(tile.px[1] + offset[1], y, self.height) else {
                    continue;
                };
                let from_y = if tile.f & 2 != 0 { size - 1 - y } else { y };
                for x in 0..size {
                    let Some(dx) = place(tile.px[0] + offset[0], x, self.width) else {
                        continue;
                    };
                    let from_x = if tile.f & 1 != 0 { size - 1 - x } else { x };
                    let p = &sheet.rgba[((sy + from_y) * sheet.width + sx + from_x) * 4..][..4];
                    let a = f32::from(p[3]) / 255.0 * alpha;
                    if a <= 0.0 {
                        continue;
                    }
                    let out = &mut self.pixels[dy * self.width + dx];
                    for k in 0..3 {
                        out[k] = f32::from(p[k]) / 255.0 * a + out[k] * (1.0 - a);
                    }
                    out[3] = a + out[3] * (1.0 - a);
                }
            }
        }
        Ok(())
    }

    /// The canvas over `base`, at the larger of the two sizes. One size must
    /// be a whole multiple of the other on each side; the smaller image is
    /// enlarged by repeating its pixels.
    pub(super) fn over(&self, base: Option<&Image>) -> Result<Image, String> {
        let [cw, ch] = [self.width, self.height];
        let [bw, bh] = base.map_or([cw, ch], |b| [b.width, b.height]);
        let fits = |small: usize, large: usize| small > 0 && large.is_multiple_of(small);
        let (width, height) = if fits(bw, cw) && fits(bh, ch) {
            (cw, ch)
        } else if fits(cw, bw) && fits(ch, bh) {
            (bw, bh)
        } else {
            return Err(format!(
                "ground.paint is {bw} x {bh} pixels and the LDtk level is {cw} x {ch}: draw the paint at {cw} x {ch}, or at a size that size divides or multiplies evenly"
            ));
        };
        let mut rgba = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let top = self.pixels[y * ch / height * cw + x * cw / width];
                let under = base.map_or([0.0; 4], |b| {
                    let p = &b.rgba[(y * bh / height * bw + x * bw / width) * 4..][..4];
                    let a = f32::from(p[3]) / 255.0;
                    let c = |k: usize| f32::from(p[k]) / 255.0 * a;
                    [c(0), c(1), c(2), a]
                });
                let a = top[3] + under[3] * (1.0 - top[3]);
                for k in 0..3 {
                    let premultiplied = top[k] + under[k] * (1.0 - top[3]);
                    let straight = if a > 0.0 { premultiplied / a } else { 0.0 };
                    rgba.push(byte(straight));
                }
                rgba.push(byte(a));
            }
        }
        Ok(Image {
            width,
            height,
            rgba,
        })
    }
}

/// The canvas row or column `step` pixels past `start`, if inside `extent`.
fn place(start: i64, step: usize, extent: usize) -> Option<usize> {
    usize::try_from(start + step as i64)
        .ok()
        .filter(|&at| at < extent)
}

fn byte(value: f32) -> u8 {
    (value * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    /// A sheet of two 2-pixel tiles side by side: red with a clear upper
    /// right pixel, then blue.
    fn sheet() -> Image {
        let rows = [[RED, CLEAR, BLUE, BLUE], [RED, RED, BLUE, BLUE]];
        Image {
            width: 4,
            height: 2,
            rgba: rows.iter().flatten().flatten().copied().collect(),
        }
    }

    fn tile(px: [i64; 2], src: [i64; 2], f: u8, a: f64) -> Tile {
        Tile { px, src, f, a }
    }

    fn pixels(image: &Image) -> Vec<[u8; 4]> {
        image
            .rgba
            .chunks_exact(4)
            .map(|p| p.try_into().unwrap())
            .collect()
    }

    #[test]
    fn tiles_flip_and_clip_to_the_level() {
        let mut canvas = Canvas::new(4, 2);
        let tiles = [
            tile([0, 0], [0, 0], 0, 1.0),
            // Mirrored across X, the clear pixel moves to the upper left.
            tile([2, 0], [0, 0], 1, 1.0),
            // Half past the right edge: only its left column lands.
            tile([3, 0], [2, 0], 0, 1.0),
        ];
        canvas.draw(&sheet(), 2, [0, 0], &tiles).unwrap();
        let image = canvas.over(None).unwrap();
        assert_eq!(
            pixels(&image),
            [RED, CLEAR, CLEAR, BLUE, RED, RED, RED, BLUE]
        );

        // Mirrored across Y, the clear pixel moves to the lower right.
        let mut canvas = Canvas::new(2, 2);
        canvas
            .draw(&sheet(), 2, [0, 0], &[tile([0, 0], [0, 0], 2, 1.0)])
            .unwrap();
        assert_eq!(pixels(&canvas.over(None).unwrap()), [RED, RED, RED, CLEAR]);
    }

    #[test]
    fn later_tiles_draw_over_earlier_ones_with_their_opacity() {
        let mut canvas = Canvas::new(2, 2);
        let tiles = [tile([0, 0], [2, 0], 0, 1.0), tile([0, 0], [0, 0], 0, 0.5)];
        canvas.draw(&sheet(), 2, [0, 0], &tiles).unwrap();
        let image = canvas.over(None).unwrap();
        // Half red over blue, and blue alone under the clear pixel.
        let mixed = [128, 0, 128, 255];
        assert_eq!(pixels(&image), [mixed, BLUE, mixed, mixed]);
    }

    #[test]
    fn layer_offsets_move_tiles() {
        let mut canvas = Canvas::new(3, 2);
        canvas
            .draw(&sheet(), 2, [1, -1], &[tile([0, 0], [2, 0], 0, 1.0)])
            .unwrap();
        assert_eq!(
            pixels(&canvas.over(None).unwrap()),
            [CLEAR, BLUE, BLUE, CLEAR, CLEAR, CLEAR]
        );
    }

    #[test]
    fn a_tile_outside_its_sheet_or_opacity_range_is_an_error() {
        let mut canvas = Canvas::new(2, 2);
        let err = canvas
            .draw(&sheet(), 2, [0, 0], &[tile([0, 0], [3, 0], 0, 1.0)])
            .unwrap_err();
        assert!(err.contains("outside the 4 x 2 tileset image"), "{err}");
        let err = canvas
            .draw(&sheet(), 2, [0, 0], &[tile([0, 0], [0, 0], 0, 1.5)])
            .unwrap_err();
        assert!(err.contains("opacity 1.5"), "{err}");
    }

    #[test]
    fn the_canvas_covers_a_base_paint_of_a_fitting_size() {
        let mut canvas = Canvas::new(2, 2);
        canvas
            .draw(&sheet(), 2, [0, 0], &[tile([0, 0], [0, 0], 0, 1.0)])
            .unwrap();
        // A 1-pixel blue base fills the clear pixel.
        let base = Image {
            width: 1,
            height: 1,
            rgba: BLUE.to_vec(),
        };
        let image = canvas.over(Some(&base)).unwrap();
        assert_eq!(pixels(&image), [RED, BLUE, RED, RED]);

        // A base twice the level's size keeps its pixels; the tiles double.
        let base = Image {
            width: 4,
            height: 4,
            rgba: BLUE.repeat(16),
        };
        let image = canvas.over(Some(&base)).unwrap();
        assert_eq!((image.width, image.height), (4, 4));
        assert_eq!(pixels(&image)[..4], [RED, RED, BLUE, BLUE]);

        let base = Image {
            width: 3,
            height: 3,
            rgba: BLUE.repeat(9),
        };
        let err = canvas.over(Some(&base)).unwrap_err();
        assert!(
            err.contains("ground.paint is 3 x 3 pixels and the LDtk level is 2 x 2"),
            "{err}"
        );
    }
}
