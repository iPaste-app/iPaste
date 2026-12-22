use super::{
    cursor::Cursor,
    framing::View,
    lerp,
    raster::{clip, coverage, radial, rows, spotlight, Color},
    Effects, Point,
};
use image::RgbaImage;
use std::{collections::VecDeque, time::Duration};

pub(super) struct Mouse {
    cursor: Option<Cursor>,
    halo: Option<Halo>,
    spot: Option<f32>,
    trail: Option<Trail>,
    point: Option<Point>,
}

struct Halo {
    color: Color,
    radius: f32,
    opacity: f32,
}

impl Mouse {
    pub(super) fn new(options: &Effects) -> Self {
        Self {
            cursor: Cursor::new(options),
            halo: options.halo.then(|| Halo {
                color: Color::hex(&options.halo_color),
                radius: options.halo_radius.max(1.0),
                opacity: options.halo_opacity.clamp(10.0, 80.0) / 100.0,
            }),
            spot: options.spotlight.then_some(options.spot_radius.max(1.0)),
            trail: options.trail.then(|| Trail::new(options)),
            point: None,
        }
    }

    pub(super) fn reset(&mut self) {
        self.point = None;
        if let Some(trail) = &mut self.trail {
            trail.segments.clear();
        }
    }

    pub(super) fn update(
        &mut self,
        position: Option<Point>,
        click: Option<Point>,
        dt: f32,
        now: Duration,
    ) {
        // Align custom cursor hotspots with the actual button event, not a
        // subsequent move that happened to be polled in the same video frame.
        let to = if self.cursor.is_some() {
            click.or(position)
        } else {
            position
        };
        if let (Some(trail), Some(from), Some(to)) = (&mut self.trail, self.point, to) {
            if dt > 0.0 && dt < 0.30 && distance2(from, to) >= 0.25 {
                trail.push(Segment {
                    from,
                    to,
                    dt,
                    at: now,
                });
            }
        }
        self.point = to;
    }

    pub(super) fn underlay(&mut self, image: &mut RgbaImage, now: Duration) {
        if let (Some(at), Some(radius)) = (self.point, self.spot) {
            spotlight(image, at, radius);
        }
        if let Some(trail) = &mut self.trail {
            trail.paint(image, now);
        }
        if let (Some(at), Some(halo)) = (self.point, &self.halo) {
            radial(image, at, halo.radius, |px, d| {
                halo.color
                    .over(px, halo.opacity * coverage(d - halo.radius));
            });
        }
    }

    pub(super) fn cursor(&self, image: &mut RgbaImage, view: View) {
        if let (Some(at), Some(cursor)) = (self.point, &self.cursor) {
            cursor.paint(image, view.project(at), view.scale());
        }
    }
}

fn distance2(a: Point, b: Point) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

struct Segment {
    from: Point,
    to: Point,
    dt: f32,
    at: Duration,
}

struct Trail {
    color: Color,
    radius: f32,
    lifetime: f32,
    segments: VecDeque<Segment>,
}

impl Trail {
    fn new(options: &Effects) -> Self {
        Self {
            color: Color::hex(&options.trail_color),
            radius: 4.0 * options.scale.clamp(0.5, 3.0).sqrt(),
            lifetime: options.trail_length.clamp(100, 800) as f32 / 1000.0,
            segments: VecDeque::with_capacity(96),
        }
    }

    fn push(&mut self, segment: Segment) {
        if self.segments.len() == self.segments.capacity() {
            self.segments.pop_front();
        }
        self.segments.push_back(segment);
    }

    fn paint(&mut self, image: &mut RgbaImage, now: Duration) {
        let life = self.lifetime;
        let remaining = |s: &Segment| 1.0 - (now - s.at).as_secs_f32() / life;
        self.segments.retain(|s| remaining(s) > 0.0);
        for s in &self.segments {
            let head = remaining(s);
            let tail = head - s.dt / life;
            let start = if tail < 0.0 {
                -tail / (head - tail)
            } else {
                0.0
            };
            self.stroke(image, lerp(s.from, s.to, start), s.to, tail.max(0.0), head);
        }
    }

    // Only visit the strip intersecting this scanline, even on a long diagonal
    // mouse move. Interpolate age along the path, not by number of samples.
    fn stroke(&self, image: &mut RgbaImage, a: Point, b: Point, tail: f32, head: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = distance2(a, b).max(0.001);
        let band = self.radius + 1.0;
        for (j, row) in rows(image, a.1.min(b.1) - band, a.1.max(b.1) + band) {
            let y = j as f32 - a.1;
            let (left, right) = if dy.abs() < 0.01 {
                (a.0, b.0)
            } else {
                let at = |h: f32| a.0 + dx * (h / dy).clamp(0.0, 1.0);
                (at(y - band), at(y + band))
            };
            for i in clip(left.min(right) - band, left.max(right) + band, row.len()) {
                let x = i as f32 - a.0;
                let t = ((x * dx + y * dy) / len2).clamp(0.0, 1.0);
                let life = tail + t * (head - tail);
                let r = 1.0 + self.radius * life;
                let d2 = (x - t * dx).powi(2) + (y - t * dy).powi(2);
                let falloff = (1.0 - d2 / (r * r)).max(0.0);
                self.color.over(&mut row[i], 0.62 * life * falloff);
            }
        }
    }
}
