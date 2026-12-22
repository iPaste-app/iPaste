use super::super::resize::for_rows;
use super::{ease, Point};
use image::RgbaImage;
use std::ops::Range;

pub(super) type Pixel = [u8; 4];

#[derive(Clone, Copy)]
pub(super) struct Color(pub(super) [u8; 3]);

impl Color {
    pub(super) const WHITE: Self = Self([255; 3]);
    pub(super) const BLACK: Self = Self([0; 3]);

    pub(super) fn hex(s: &str) -> Self {
        let rgb = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0x3986ff);
        let [_, r, g, b] = rgb.to_be_bytes();
        Self([r, g, b])
    }

    // Straight-alpha source over. Desktop captures normally take the opaque path.
    #[inline]
    pub(super) fn over(self, pixel: &mut Pixel, opacity: f32) {
        let a = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        if a == 0 {
            return;
        }
        let (src, dst, sum) = if pixel[3] == 255 {
            (a, 255 - a, 255)
        } else {
            let dst = u32::from(pixel[3]) * (255 - a);
            let sum = a * 255 + dst;
            pixel[3] = ((sum + 127) / 255) as u8;
            (a * 255, dst, sum)
        };
        for (out, color) in pixel[..3].iter_mut().zip(self.0) {
            *out = ((u32::from(color) * src + u32::from(*out) * dst + sum / 2) / sum) as u8;
        }
    }
}

// Integer coordinates are pixel centers. All drawing, including off-edge
// cursors and ripples, is clipped before indexing a scanline.
pub(super) fn clip(low: f32, high: f32, limit: usize) -> Range<usize> {
    let end = ((high.floor() + 1.0) as usize).min(limit);
    (low.ceil() as usize).min(end)..end
}

pub(super) fn rows(
    image: &mut RgbaImage,
    top: f32,
    bottom: f32,
) -> impl Iterator<Item = (usize, &mut [Pixel])> {
    let w = image.width() as usize;
    let ys = clip(top, bottom, image.height() as usize);
    let pixels = image.as_mut().as_chunks_mut::<4>().0;
    let lines = pixels[ys.start * w..ys.end * w].chunks_exact_mut(w);
    ys.zip(lines)
}

pub(super) fn area(
    image: &mut RgbaImage,
    [left, top, right, bottom]: [f32; 4],
    shade: impl Fn(&mut Pixel, f32, f32),
) {
    let xs = clip(left, right, image.width() as usize);
    for (y, row) in rows(image, top, bottom) {
        for x in xs.clone() {
            shade(&mut row[x], x as f32, y as f32);
        }
    }
}

pub(super) fn radial(
    image: &mut RgbaImage,
    (x, y): Point,
    radius: f32,
    shade: impl Fn(&mut Pixel, f32),
) {
    let r = radius + 0.5;
    for (j, row) in rows(image, y - r, y + r) {
        let dy = j as f32 - y;
        let span = (r * r - dy * dy).max(0.0).sqrt();
        for i in clip(x - span, x + span, row.len()) {
            let dx = i as f32 - x;
            shade(&mut row[i], (dx * dx + dy * dy).sqrt());
        }
    }
}

// Signed distance to the edge, with a one-pixel antialiasing ramp.
pub(super) fn coverage(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn dim(row: &mut [Pixel]) {
    // Dim two pixels at a time, rounding RGB down and preserving both alphas.
    let (pairs, tail) = row.as_flattened_mut().as_chunks_mut::<8>();
    for pair in pairs {
        let value = u64::from_le_bytes(*pair);
        *pair = ((value & 0xff00_0000_ff00_0000) | ((value & 0x00fe_fefe_00fe_fefe) >> 1))
            .to_le_bytes();
    }
    if let [r, g, b, _] = tail {
        *r >>= 1;
        *g >>= 1;
        *b >>= 1;
    }
}

pub(super) fn spotlight(image: &mut RgbaImage, (x, y): Point, radius: f32) {
    let feather = (radius * 0.22).clamp(3.0, 36.0);
    let outer = radius + feather;
    let (w, h) = (image.width() as usize, image.height() as usize);
    let pixels = &mut image.as_mut().as_chunks_mut::<4>().0[..w * h];
    for_rows(pixels, w, |j, row| {
        let dy = j as f32 - y;
        if dy.abs() >= outer {
            return dim(row);
        }
        let half = (outer * outer - dy * dy).sqrt();
        let lit = clip(x - half, x + half, row.len());
        dim(&mut row[..lit.start]);
        dim(&mut row[lit.end..]);
        for i in lit {
            let dx = i as f32 - x;
            let d2 = dx * dx + dy * dy;
            if d2 > radius * radius {
                let light = 1.0 - 0.5 * ease((d2.sqrt() - radius) / feather);
                let shade = |c: u8| (c as f32 * light + 0.5) as u8;
                let [r, g, b, a] = row[i];
                row[i] = [shade(r), shade(g), shade(b), a];
            }
        }
    });
}

#[inline]
pub(super) fn segment_distance2((x, y): Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (px, py) = (x - a.0, y - a.1);
    let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (px - dx * t).powi(2) + (py - dy * t).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn spotlight_preserves_alpha_and_rounds_only_the_feather() {
        let src = RgbaImage::from_fn(37, 29, |x, y| {
            let v = (x * 79 + y * 53) as u8;
            Rgba([v, 255 - v, 101, (x * y) as u8])
        });
        for (x, y, radius) in [(17.0, 13.0, 5.0), (0.25, 1.75, 3.25), (36.5, 26.0, 15.0)] {
            let mut image = src.clone();
            spotlight(&mut image, (x, y), radius);
            let feather = (radius * 0.22).clamp(3.0, 36.0);
            let outer = radius + feather;
            for (i, j, px) in image.enumerate_pixels() {
                let (dx, dy) = (i as f32 - x, j as f32 - y);
                let d2 = dx * dx + dy * dy;
                let mut expected = src[(i, j)];
                for c in &mut expected.0[..3] {
                    if dy.abs() >= outer || d2 > outer * outer {
                        *c /= 2;
                    } else if d2 > radius * radius {
                        let light = 1.0 - 0.5 * ease((d2.sqrt() - radius) / feather);
                        *c = (*c as f32 * light + 0.5) as u8;
                    }
                }
                assert_eq!(*px, expected, "({i}, {j}) around ({x}, {y})");
            }
        }
    }
}
