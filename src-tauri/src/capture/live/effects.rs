//! Compositing in final frame coordinates, driven exclusively by the recording clock.
mod clicks;
mod cursor;
mod framing;
mod keys;
mod mouse;
mod raster;
mod zoom;

use super::{input::Snapshot, motion::ease, options::Effects};
use image::RgbaImage;
use std::time::Duration;

type Point = (f32, f32);

fn lerp(a: Point, b: Point, t: f32) -> Point {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

pub(super) struct Painter {
    mouse: mouse::Mouse,
    clicks: clicks::Clicks,
    camera: Option<zoom::Camera>,
    show_keys: bool,
    badge: Option<keys::Badge>,
    last: Duration,
}

impl Painter {
    pub(super) fn new(options: Effects) -> Self {
        Self {
            mouse: mouse::Mouse::new(&options),
            clicks: clicks::Clicks::new(&options),
            camera: options.zoom.then(zoom::Camera::default),
            show_keys: options.keys,
            badge: None,
            last: Duration::ZERO,
        }
    }

    pub(super) fn paint(&mut self, image: &mut RgbaImage, snapshot: Snapshot, elapsed: Duration) {
        let (width, height) = image.dimensions();
        if elapsed < self.last {
            self.reset();
        }
        if width == 0 || height == 0 {
            return;
        }
        let dt = (elapsed - self.last).as_secs_f32();
        self.last = elapsed;
        let inside =
            |&(x, y): &Point| x >= 0.0 && y >= 0.0 && x < width as f32 && y < height as f32;
        let mut target = None;
        for (x, y, button) in snapshot.clicks {
            if button <= 2 && inside(&(x, y)) {
                self.clicks.push((x, y), button, elapsed);
                target = Some((x, y));
            }
        }

        let raw = snapshot.position.filter(inside);
        self.mouse.update(
            snapshot.filtered.filter(inside).or(raw),
            target,
            dt,
            elapsed,
        );
        self.mouse.underlay(image, elapsed);
        self.clicks.paint(image, elapsed);

        // The OS cursor is already in the captured pixels. Draw custom cursors
        // at output resolution and keep the keyboard badge fixed to the screen.
        let view = self
            .camera
            .as_mut()
            .map(|camera| camera.apply(image, raw, target, elapsed))
            .unwrap_or_default();
        self.mouse.cursor(image, view);
        if self.show_keys {
            if let Some(badge) = snapshot
                .shortcut
                .and_then(|label| keys::Badge::new(label, elapsed))
            {
                self.badge = Some(badge);
            }
            if let Some(badge) = &self.badge {
                if !badge.paint(image, elapsed) {
                    self.badge = None;
                }
            }
        }
    }

    pub(super) fn reset(&mut self) {
        self.last = Duration::ZERO;
        self.mouse.reset();
        self.clicks.clear();
        if let Some(camera) = &mut self.camera {
            camera.reset();
        }
        self.badge = None;
    }
}
