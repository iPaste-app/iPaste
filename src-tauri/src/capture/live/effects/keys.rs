//! A tiny, resolution-independent stroke alphabet for the input allowlist.
use super::{
    ease,
    raster::{area, coverage, segment_distance2, Color},
};
use image::RgbaImage;
use std::time::Duration;

const LIFETIME: f32 = 1.35;
const TRACKING: f32 = 3.5;

pub(super) struct Badge {
    label: String,
    width: f32,
    at: Duration,
}

impl Badge {
    pub(super) fn new(label: String, at: Duration) -> Option<Self> {
        // Never fall back to rendering arbitrary text or a lone printable key.
        let chord = label.split_once('+')?;
        if !matches!(
            chord,
            ("Ctrl" | "Cmd", "C" | "V" | "Z" | "S") | ("Alt" | "Cmd", "Tab")
        ) {
            return None;
        }
        let width = label.bytes().map(advance).sum::<f32>() - TRACKING;
        Some(Self { label, width, at })
    }

    pub(super) fn paint(&self, image: &mut RgbaImage, now: Duration) -> bool {
        let remaining = LIFETIME - (now - self.at).as_secs_f32();
        if remaining <= 0.0 {
            return false;
        }
        let alpha = ease(remaining / 0.28);
        let (w, h) = (image.width() as f32, image.height() as f32);
        let unit = (0.93 + h / 2400.0)
            .min(2.5)
            .min(w / (self.width + 24.0))
            .min(h / 32.0);
        if unit < 0.65 {
            return true;
        }
        let cx = (w - 1.0) * 0.5;
        let cy = h - (0.05 * h).clamp(4.0 * unit, 34.0 * unit) - 12.0 * unit;
        let half_w = (self.width * 0.5 + 9.0) * unit;
        let half_h = 12.0 * unit;
        let r = 6.0 * unit;
        let bounds = [
            cx - half_w - 1.0,
            cy - half_h - 1.0,
            cx + half_w + 1.0,
            cy + half_h + 1.0,
        ];
        area(image, bounds, |px, x, y| {
            let dx = ((x - cx).abs() - half_w + r).max(0.0);
            let dy = ((y - cy).abs() - half_h + r).max(0.0);
            let d = (dx * dx + dy * dy).sqrt() - r;
            Color([18, 21, 28]).over(px, alpha * 0.90 * coverage(d));
            Color::WHITE.over(px, alpha * 0.24 * coverage((d + 0.5).abs() - 0.5));
        });

        let mut x = cx - self.width * unit * 0.5;
        let y = cy - 5.0 * unit;
        for c in self.label.bytes() {
            let (width, path) = glyph(c);
            let plus = c == b'+';
            let left = if plus { x + 2.0 * unit } else { x };
            let right = left + width as f32 * unit;
            let pad = 0.82 * unit + 0.5;
            let opacity = if plus { 0.66 * alpha } else { alpha };
            area(
                image,
                [left - pad, y - pad, right + pad, y + 10.0 * unit + pad],
                |px, i, j| {
                    let p = ((i - left) / unit, (j - y) / unit);
                    let mut nearest = f32::MAX;
                    for edge in path.windows(2) {
                        let (a, b) = (edge[0], edge[1]);
                        if a != MOVE && b != MOVE {
                            let point = |(x, y): Vertex| (x as f32, y as f32);
                            nearest = nearest.min(segment_distance2(p, point(a), point(b)));
                        }
                    }
                    Color::WHITE.over(px, opacity * coverage((nearest.sqrt() - 0.82) * unit));
                },
            );
            x += advance(c) * unit;
        }
        true
    }
}

fn advance(c: u8) -> f32 {
    glyph(c).0 as f32 + TRACKING + if c == b'+' { 4.0 } else { 0.0 }
}

type Vertex = (i8, i8);
const MOVE: Vertex = (-1, -1); // pen up

// Width and centerline on a ten-unit cap-height grid. Round stroke ends and
// joins come from the minimum distance, not overlapping translucent segments.
#[rustfmt::skip]
fn glyph(c: u8) -> (u8, &'static [Vertex]) {
    match c {
        b'A' => (8, &[(0,10),(4,0),(8,10),MOVE,(2,7),(6,7)]),
        b'C' => (7, &[(7,1),(5,0),(3,0),(1,1),(0,3),(0,7),(1,9),(3,10),(5,10),(7,9)]),
        b'S' => (7, &[(7,1),(5,0),(2,0),(0,1),(0,3),(1,4),(6,6),(7,7),(7,9),(5,10),(2,10),(0,9)]),
        b'T' => (8, &[(0,0),(8,0),MOVE,(4,0),(4,10)]),
        b'V' => (8, &[(0,0),(4,10),(8,0)]),
        b'Z' => (7, &[(0,0),(7,0),(0,10),(7,10)]),
        b'a' => (5, &[(0,4),(2,3),(4,3),(5,4),(5,10),MOVE,(5,6),(2,6),(0,7),(0,9),(1,10),(3,10),(5,9)]),
        b'b' => (6, &[(0,0),(0,10),MOVE,(0,5),(2,3),(4,3),(6,5),(6,8),(4,10),(2,10),(0,8)]),
        b'd' => (6, &[(6,0),(6,10),MOVE,(6,5),(4,3),(2,3),(0,5),(0,8),(2,10),(4,10),(6,8)]),
        b'l' => (1, &[(0,0),(0,9),(1,10)]),
        b'm' => (10, &[(0,10),(0,3),MOVE,(0,5),(2,3),(4,3),(5,5),(5,10),MOVE,(5,5),(7,3),(9,3),(10,5),(10,10)]),
        b'r' => (4, &[(0,10),(0,3),MOVE,(0,6),(1,4),(3,3),(4,3)]),
        b't' => (4, &[(1,1),(1,8),(2,10),(4,10),MOVE,(0,3),(4,3)]),
        b'+' => (6, &[(0,5),(6,5),MOVE,(3,2),(3,8)]),
        _ => (0, &[]),
    }
}
