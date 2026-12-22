use super::super::resize::{for_rows, unpack, weighted, LANES};
use super::{
    framing::{Framing, View},
    raster::Pixel,
    Point,
};
use image::RgbaImage;
use std::time::Duration;

#[derive(Default)]
pub(super) struct Camera {
    framing: Framing,
    columns: Vec<Tap>,
    lines: Vec<Pixel>,
}

impl Camera {
    pub(super) fn reset(&mut self) {
        self.framing = Framing::default();
        self.lines = Vec::new();
    }

    pub(super) fn apply(
        &mut self,
        image: &mut RgbaImage,
        mouse: Option<Point>,
        click: Option<Point>,
        now: Duration,
    ) -> View {
        let size = ((image.width() - 1) as f32, (image.height() - 1) as f32);
        let Some(view) = self.framing.sample(size, mouse, click, now) else {
            self.lines = Vec::new();
            return View::default();
        };
        if view.crop > 0.0 {
            self.resample(image, view.pivot, view.crop);
        }
        view
    }

    // Write just the visible horizontal samples to camera-local scratch. Once
    // that pass joins, all output rows can overwrite the input independently,
    // including those on either side of a fractional pivot.
    fn resample(&mut self, image: &mut RgbaImage, pivot: Point, crop: f32) {
        let (w, h) = (image.width() as usize, image.height() as usize);
        let pixels = &mut image.as_mut().as_chunks_mut::<4>().0[..w * h];
        self.columns.clear();
        self.columns
            .extend((0..w).map(|x| Tap::new(x, pivot.0, crop, w)));
        let vertical = |y| Tap::new(y, pivot.1, crop, h);
        let first = vertical(0).indices().0;
        let last = vertical(h - 1).indices().1;

        // Keep capacity through the attack and release, not across a reset.
        if self.lines.len() != w * h {
            self.lines = vec![[0; 4]; w * h];
        }
        let lines = &mut self.lines[..(last - first + 1) * w];
        for_rows(lines, w, |i, dst| {
            let start = (first + i) * w;
            let src = &pixels[start..start + w];
            for (px, &tap) in dst.iter_mut().zip(&self.columns) {
                let (a, b) = tap.indices();
                *px = tap.mix(src[a], src[b]);
            }
        });
        for_rows(pixels, w, |y, dst| {
            let tap = vertical(y);
            let (a, b) = tap.indices();
            let start = (a - first) * w;
            let top = &lines[start..start + w];
            if a == b {
                dst.copy_from_slice(top);
                return;
            }
            let bottom = &lines[start + w..start + 2 * w];
            tap.mix_row(dst, top, bottom);
        });
    }
}

// Eight fractional bits suffice for subpixel motion. Zoom rounds after each
// pass, including alpha, unlike the single rounding used for downscaling.
#[derive(Clone, Copy)]
struct Tap(u32);

impl Tap {
    fn new(i: usize, pivot: f32, crop: f32, len: usize) -> Self {
        let x = i as f32 + (pivot - i as f32) * crop;
        Self((x.clamp(0.0, (len - 1) as f32) * 256.0 + 0.5) as u32)
    }

    #[inline]
    fn indices(self) -> (usize, usize) {
        ((self.0 >> 8) as usize, self.0.div_ceil(256) as usize)
    }

    #[inline]
    fn rounded(self, a: u64, b: u64) -> u64 {
        const ROUND: u64 = 0x0080_0080_0080_0080;
        weighted(a, b, u64::from(self.0 & 255)).wrapping_add(ROUND)
    }

    #[inline]
    fn mix(self, a: Pixel, b: Pixel) -> Pixel {
        let lanes = (self.rounded(unpack(a), unpack(b)) >> 8) & LANES;
        ((lanes | (lanes >> 24)) as u32).to_le_bytes()
    }

    // A vertical tap is shared by the entire row. Blend two adjacent pixels
    // together, without spreading and repacking each one individually.
    fn mix_row(self, dst: &mut [Pixel], top: &[Pixel], bottom: &[Pixel]) {
        let (pairs, tail) = dst.as_flattened_mut().as_chunks_mut::<8>();
        if !tail.is_empty() {
            let last = top.len() - 1;
            tail.copy_from_slice(&self.mix(top[last], bottom[last]));
        }
        let top = top.as_flattened().as_chunks::<8>().0;
        let bottom = bottom.as_flattened().as_chunks::<8>().0;
        for ((px, &p), &q) in pairs.iter_mut().zip(top).zip(bottom) {
            let a = u64::from_le_bytes(p);
            let b = u64::from_le_bytes(q);
            let rb = self.rounded(a & LANES, b & LANES);
            let ga = self.rounded((a >> 8) & LANES, (b >> 8) & LANES);
            *px = (((rb >> 8) & LANES) | (ga & !LANES)).to_le_bytes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::lerp;
    use super::*;
    use image::Rgba;

    #[test]
    fn in_place_zoom_reads_original_neighbors_even_across_the_pivot() {
        let mut camera = Camera::default();
        for (w, h) in [(1, 1), (1, 9), (8, 1), (8, 7), (9, 8)] {
            let source = RgbaImage::from_fn(w, h, |x, y| {
                let v = ((x + y) % 2 * 255) as u8;
                Rgba([v, (x * 29) as u8, (y * 31) as u8, 255 - v])
            });
            for f in [0.0, 0.125, 0.5, 0.75, 1.0] {
                let pivot = (f * (w - 1) as f32, (1.0 - f) * (h - 1) as f32);
                for crop in [0.375, 0.1837, 0.0001] {
                    let mut out = source.clone();
                    camera.resample(&mut out, pivot, crop);
                    for (x, y, pixel) in out.enumerate_pixels() {
                        let (u, v) = lerp((x as f32, y as f32), pivot, crop);
                        let quantize = |t: f32| (t * 256.0).round() / 256.0;
                        let (u, v) = (quantize(u), quantize(v));
                        let mix = |a: u8, b: u8, t: f32| {
                            (a as f32 * (1.0 - t) + b as f32 * t).round() as u8
                        };
                        for k in 0..4 {
                            let row = |j| {
                                mix(
                                    source[(u.floor() as u32, j)][k],
                                    source[(u.ceil() as u32, j)][k],
                                    u.fract(),
                                )
                            };
                            let expected =
                                mix(row(v.floor() as u32), row(v.ceil() as u32), v.fract());
                            assert_eq!(pixel[k], expected, "({x},{y}) around {pivot:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn large_zoom_reuses_scratch_only_during_the_shot() {
        let mut camera = Camera::default();
        let mut image = RgbaImage::new(1537, 1101);
        let pivot = (732.5, 567.125);
        camera.apply(&mut image, None, None, Duration::ZERO);
        camera.apply(&mut image, None, Some(pivot), Duration::ZERO);
        assert_eq!(camera.lines.capacity(), 0);
        let mut scratch = None;
        for (ms, color) in [(150, [255, 1, 17, 0]), (500, [7, 231, 253, 201])] {
            let width = image.width() as usize;
            let pixels = image.as_mut().as_chunks_mut::<4>().0;
            pixels.fill(color);
            // The upper edge falls outside the crop in both sampled frames.
            pixels[..width].fill([0; 4]);
            camera.apply(&mut image, None, None, Duration::from_millis(ms));
            assert!(!camera.lines.is_empty());
            assert_eq!(
                *scratch.get_or_insert(camera.lines.as_ptr()),
                camera.lines.as_ptr()
            );
            assert!(image.pixels().all(|p| p.0 == color));
        }
        camera.apply(&mut image, None, None, Duration::from_secs(4));
        assert_eq!(camera.lines.capacity(), 0);
    }
}
