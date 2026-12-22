use super::{
    raster::{area, coverage, segment_distance2, Color},
    Effects, Point,
};
use image::RgbaImage;

pub(super) struct Cursor {
    scale: f32,
    fill: Color,
    outline: Color,
    dot: bool,
}

impl Cursor {
    pub(super) fn new(options: &Effects) -> Option<Self> {
        let (fill, outline) = match options.mouse.as_str() {
            "white" => (Color::WHITE, Color::BLACK),
            "black" => (Color::BLACK, Color::WHITE),
            "accent" | "dot" => (Color::hex(&options.color), Color::WHITE),
            // In system mode the desktop already contains the pointer.
            _ => return None,
        };
        Some(Self {
            scale: options.scale.clamp(0.5, 3.0),
            fill,
            outline,
            dot: options.mouse == "dot",
        })
    }

    pub(super) fn paint(&self, image: &mut RgbaImage, (x, y): Point, zoom: f32) {
        let s = self.scale * zoom;
        let stroke = (1.35 * s).max(1.0);
        let blur = 1.8 * s;
        let pad = stroke + blur + 0.5;
        let bounds = if self.dot {
            let r = 5.5 * s + pad;
            [x - r, y - r, x + r, y + r]
        } else {
            [x - pad, y - pad, x + 15.0 * s + pad, y + 22.0 * s + pad]
        };
        area(image, bounds, |px, i, j| {
            let (dx, dy) = (i - x, j - y);
            let d = if self.dot {
                (dx * dx + dy * dy).sqrt() - 5.5 * s
            } else {
                arrow_distance(dx / s, dy / s) * s
            };
            let edge = d - stroke;
            let shadow = (1.0 - edge / blur).clamp(0.0, 1.0);
            Color::BLACK.over(px, 0.34 * shadow * shadow);
            self.outline.over(px, coverage(edge));
            self.fill.over(px, coverage(d));
        });
    }
}

// One signed-distance contour gives the concave arrow a consistent rounded
// stroke at fractional scales, without a bitmap for each size or subpixel phase.
fn arrow_distance(x: f32, y: f32) -> f32 {
    const PATH: [Point; 7] = [
        (0.75, 0.65),
        (0.75, 18.25),
        (5.0, 13.95),
        (8.35, 21.5),
        (11.8, 19.9),
        (8.45, 12.65),
        (14.9, 12.65),
    ];
    let (mut ax, mut ay) = PATH[PATH.len() - 1];
    let mut nearest = f32::MAX;
    let mut inside = false;
    for (bx, by) in PATH {
        let (dx, dy) = (bx - ax, by - ay);
        let (px, py) = (x - ax, y - ay);
        nearest = nearest.min(segment_distance2((x, y), (ax, ay), (bx, by)));
        if (ay > y) != (by > y) && px < py * dx / dy {
            inside = !inside;
        }
        (ax, ay) = (bx, by);
    }
    if inside {
        -nearest.sqrt()
    } else {
        nearest.sqrt()
    }
}
