//! Precompute resampling coordinates once per recording, not once per frame.
//! Most captures at native resolution skip allocation and interpolation entirely.
use image::RgbaImage;
use rayon::{prelude::*, ThreadPool, ThreadPoolBuilder};
use std::{sync::OnceLock, thread};

type Pixel = [u8; 4];

// Shared by the three full-frame operations only. No frame or scratch storage
// belongs to the pool, and native captures without effects never initialize it.
fn frame_pool() -> Option<&'static ThreadPool> {
    static POOL: OnceLock<Option<ThreadPool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let workers = thread::available_parallelism().ok()?.get().min(3);
        if workers < 2 {
            return None;
        }
        ThreadPoolBuilder::new()
            .num_threads(workers)
            .thread_name(|i| format!("capture-pixels-{i}"))
            .build()
            .ok()
    })
    .as_ref()
}

pub(super) fn for_rows(
    pixels: &mut [Pixel],
    width: usize,
    render: impl Fn(usize, &mut [Pixel]) + Sync,
) {
    if pixels.len() >= 1024 * 1024 {
        if let Some(pool) = frame_pool() {
            // Split into a handful of contiguous strips, not a task per scanline.
            let min_rows = (pixels.len() / width / 16).max(1);
            return pool.install(|| {
                pixels
                    .par_chunks_exact_mut(width)
                    .enumerate()
                    .with_min_len(min_rows)
                    .for_each(|(y, row)| render(y, row));
            });
        }
    }
    for (y, row) in pixels.chunks_exact_mut(width).enumerate() {
        render(y, row);
    }
}

// Spread RGBA into four 16-bit lanes (R, B, G, A), leaving eight bits per
// channel for interpolation. The same layout is used by click zoom.
pub(super) const LANES: u64 = 0x00ff_00ff_00ff_00ff;

#[inline]
pub(super) fn unpack(pixel: Pixel) -> u64 {
    let p = u64::from(u32::from_le_bytes(pixel));
    (p | (p << 24)) & LANES
}

#[inline]
pub(super) fn weighted(a: u64, b: u64, weight: u64) -> u64 {
    // a * (256 - weight) + b * weight with one multiply. The difference
    // can be negative; the final sum fits each lane without a carry.
    (a << 8).wrapping_add(b.wrapping_sub(a).wrapping_mul(weight))
}

struct Sample {
    left: usize,
    right: usize,
    weight: u64,
}

fn axis(source: u32, target: u32, stride: usize) -> Vec<Sample> {
    (0..target)
        .map(|index| {
            let center = (f64::from(index) + 0.5) * f64::from(source) / f64::from(target) - 0.5;
            let left = center.floor() as usize;
            Sample {
                left: left * stride,
                right: (left + 1).min(source as usize - 1) * stride,
                weight: (center.fract() * 256.0).round() as u64,
            }
        })
        .collect()
}

// Keep all eight horizontal fractional bits until the vertical pass. Widen
// R and G into separate 32-bit lanes; B is the remaining visible channel.
#[inline]
fn bilinear(top: u64, bottom: u64, weight: u64) -> Pixel {
    const RG: u64 = 0x0000_ffff_0000_ffff;
    let rg = weighted(top & RG, bottom & RG, weight).wrapping_add(0x0000_8000_0000_8000);
    let blue = weighted((top >> 16) & 0xffff, (bottom >> 16) & 0xffff, weight).wrapping_add(0x8000);
    [(rg >> 16) as u8, (rg >> 48) as u8, (blue >> 16) as u8, 255]
}

// 4K -> 1080p is exactly a rounded 2x2 mean, without column lookups.
fn half_row(out: &mut [Pixel], top: &[Pixel], bottom: &[Pixel]) {
    let top = top.as_chunks::<2>().0;
    let bottom = bottom.as_chunks::<2>().0;
    for ((pixel, &[a, b]), &[c, d]) in out.iter_mut().zip(top).zip(bottom) {
        let a = u32::from_le_bytes(a);
        let b = u32::from_le_bytes(b);
        let c = u32::from_le_bytes(c);
        let d = u32::from_le_bytes(d);
        let sum = |mask: u32| (a & mask) + (b & mask) + (c & mask) + (d & mask);
        let rb = (sum(0x00ff_00ff) + 0x0002_0002) >> 2;
        let g = (sum(0x0000_ff00) + 0x0000_0200) >> 2;
        *pixel = ((rb & 0x00ff_00ff) | (g & 0x0000_ff00) | 0xff00_0000).to_le_bytes();
    }
}

pub(super) struct Resizer {
    x: Vec<Sample>,
    y: Vec<Sample>,
    trim: Option<(u32, u32)>,
}

impl Resizer {
    pub(super) fn new(source: (u32, u32), target: (u32, u32)) -> Self {
        // Chroma alignment alone must not blur all the text in an odd-sized
        // crop. Trim the trailing row/column, keeping the top-left pixel grid.
        if source.0 - target.0 <= 1 && source.1 - target.1 <= 1 {
            return Self {
                x: vec![],
                y: vec![],
                trim: (source != target).then_some(target),
            };
        }
        Self {
            x: axis(source.0, target.0, 1),
            y: axis(source.1, target.1, source.0 as usize),
            trim: None,
        }
    }

    pub(super) fn scaled(&self) -> bool {
        !self.x.is_empty()
    }

    #[cfg(test)]
    pub(super) fn resize(&mut self, image: RgbaImage) -> RgbaImage {
        self.process(image, None).0
    }

    // Only a true downscale leaves a separate capture buffer to recycle.
    pub(super) fn process(
        &mut self,
        image: RgbaImage,
        spare: Option<RgbaImage>,
    ) -> (RgbaImage, Option<RgbaImage>) {
        if let Some((width, height)) = self.trim {
            let stride = image.width() as usize * 4;
            let row = width as usize * 4;
            let mut bytes = image.into_raw();
            if stride != row {
                for i in 1..height as usize {
                    bytes.copy_within(i * stride..i * stride + row, i * row);
                }
            }
            bytes.truncate(row * height as usize);
            return (RgbaImage::from_raw(width, height, bytes).unwrap(), None);
        }
        if !self.scaled() {
            return (image, None);
        }
        let (w, h) = (self.x.len(), self.y.len());
        let size = (w as u32, h as u32);
        let mut out = spare
            .filter(|buf| buf.dimensions() == size)
            .unwrap_or_else(|| RgbaImage::new(size.0, size.1));
        let stride = image.width() as usize;
        let data = image.as_raw().as_chunks::<4>().0;
        let pixels = &mut out.as_mut().as_chunks_mut::<4>().0[..w * h];
        let half = image.dimensions() == (size.0 * 2, size.1 * 2);
        for_rows(pixels, w, |y, dst| {
            let row = &self.y[y];
            let top = &data[row.left..row.left + stride];
            let bottom = &data[row.right..row.right + stride];
            if half {
                return half_row(dst, top, bottom);
            }
            for (pixel, col) in dst.iter_mut().zip(&self.x) {
                let mix = |line: &[Pixel]| {
                    weighted(unpack(line[col.left]), unpack(line[col.right]), col.weight)
                };
                *pixel = bilinear(mix(top), mix(bottom), row.weight);
            }
        });
        (out, Some(image))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn handles_portrait_odd_sizes_and_one_pixel_axes() {
        for (source, target) in [((3, 5), (2, 4)), ((1, 5), (1, 2)), ((9, 7), (9, 7))] {
            let pixel = Rgba([1, 178, 255, 255]);
            let src = RgbaImage::from_pixel(source.0, source.1, pixel);
            let out = Resizer::new(source, target).resize(src);
            assert_eq!(out.dimensions(), target);
            assert!(out.pixels().all(|p| *p == pixel));
        }
    }

    #[test]
    fn native_and_chroma_trim_keep_the_original_storage_and_pixel_grid() {
        let src = RgbaImage::from_fn(5, 3, |x, y| Rgba([x as u8, y as u8, 0, 17]));
        for target in [(5, 3), (4, 3), (5, 2), (4, 2)] {
            let input = src.clone();
            let ptr = input.as_raw().as_ptr();
            let mut resizer = Resizer::new(src.dimensions(), target);
            assert!(!resizer.scaled());
            let spare = RgbaImage::new(target.0, target.1);
            let (out, original) = resizer.process(input, Some(spare));
            assert!(original.is_none());
            assert_eq!(out.as_raw().as_ptr(), ptr);
            assert_eq!(out.dimensions(), target);
            for (x, y, pixel) in out.enumerate_pixels() {
                assert_eq!(pixel, src.get_pixel(x, y));
            }
        }
    }

    #[test]
    fn scaled_frames_reuse_only_matching_spares_and_return_the_untouched_input() {
        let mut resizer = Resizer::new((12, 8), (6, 4));
        let src = RgbaImage::from_pixel(12, 8, Rgba([255, 0, 73, 11]));
        let spare = RgbaImage::new(6, 4);
        let src_ptr = src.as_raw().as_ptr();
        let out_ptr = spare.as_raw().as_ptr();
        let (out, original) = resizer.process(src, Some(spare));
        let original = original.unwrap();
        assert_eq!(original.as_raw().as_ptr(), src_ptr);
        assert_eq!(
            original,
            RgbaImage::from_pixel(12, 8, Rgba([255, 0, 73, 11]))
        );
        assert_eq!(out.as_raw().as_ptr(), out_ptr);
        assert_eq!(out, RgbaImage::from_pixel(6, 4, Rgba([255, 0, 73, 255])));
        let (again, _) = resizer.process(original, Some(RgbaImage::new(4, 6)));
        assert_eq!(again, out);
    }

    #[test]
    fn downscaling_matches_single_rounding_per_channel() {
        let axis = |i: u32, from: u32, to: u32| {
            let c = (i as f64 + 0.5) * from as f64 / to as f64 - 0.5;
            let a = c.floor() as u32;
            (a, (a + 1).min(from - 1), (c.fract() * 256.0).round() as u32)
        };
        for ((sw, sh), (w, h)) in [
            ((14, 10), (7, 5)),
            ((17, 11), (9, 6)),
            ((1, 9), (1, 4)),
            ((17, 1), (6, 1)),
            ((1026, 3), (1025, 1)), // includes a weight rounded up to 256
        ] {
            let src = RgbaImage::from_fn(sw, sh, |x, y| {
                let v = (x * 83 + y * 47) as u8;
                Rgba([v, 255 - v, (x * y * 13) as u8, (x + y) as u8])
            });
            let out = Resizer::new((sw, sh), (w, h)).resize(src.clone());
            assert_eq!(out.dimensions(), (w, h));
            for (x, y, px) in out.enumerate_pixels() {
                let (l, r, u) = axis(x, sw, w);
                let (t, b, v) = axis(y, sh, h);
                for k in 0..3 {
                    let row =
                        |j| u32::from(src[(l, j)][k]) * (256 - u) + u32::from(src[(r, j)][k]) * u;
                    let sum = row(t) * (256 - v) + row(b) * v;
                    assert_eq!(px[k], ((sum + 32768) >> 16) as u8, "({x}, {y}) channel {k}");
                }
                assert_eq!(px[3], 255);
            }
        }
    }
}
