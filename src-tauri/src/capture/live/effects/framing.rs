//! A live, causal camera: no delayed frames or knowledge of future clicks.
//! Normalised pivots stay within the source even for a click in a corner.
use super::Point;
use crate::capture::live::motion::{ease, Spring, TUNING};
use std::time::Duration;

#[cfg(test)]
mod tests;

#[derive(Default, Clone, Copy)]
pub(super) struct View {
    pub(super) pivot: Point,
    pub(super) crop: f32,
}

impl View {
    pub(super) fn scale(self) -> f32 {
        (1.0 - self.crop).recip()
    }

    // Exact inverse of the pixel sampler in zoom.rs. The vector cursor is
    // rasterised once at its final size instead of enlarging a bitmap of it.
    pub(super) fn project(self, point: Point) -> Point {
        let axis = |p: f32, pivot: f32| (p - self.crop * pivot) * self.scale();
        (axis(point.0, self.pivot.0), axis(point.1, self.pivot.1))
    }
}

struct Axis {
    pivot: Spring,
    goal: f32,
    previous: Option<f32>,
    speed: f32,
}

impl Axis {
    fn compose(click: f32) -> f32 {
        // Frame the subject slightly towards centre without pulling every
        // button to the middle of the viewport.
        (0.5 + (click - 0.5) * 1.8).clamp(0.0, 1.0)
    }

    fn new(click: f32) -> Self {
        let goal = Self::compose(click);
        Self {
            pivot: Spring::at(goal),
            goal,
            previous: Some(click),
            speed: 0.0,
        }
    }

    fn follow(&mut self, point: Option<f32>, clicked: bool, crop: f32, dt: f32) -> bool {
        let full = 1.0 - TUNING.scale.recip();
        let centre = |p: f32| 0.5 + (p - 0.5) * full;
        let mut moving = false;
        let mut urgency = 0.0;
        if let Some(p) = point {
            let delta = p - self.previous.unwrap_or(p);
            if clicked || dt <= 0.0 || dt > 0.15 || delta.abs() > 0.18 {
                self.speed = 0.0;
            } else {
                if delta * self.speed < 0.0 {
                    self.speed = 0.0;
                }
                self.speed += (delta / dt - self.speed) * (1.0 - (-dt / 0.042).exp());
            }
            // A nearby second press extends the hold, not a new camera move.
            // A distant press retargets the existing spring without cutting.
            let safe = TUNING.safe_zone / TUNING.scale;
            let lead = (self.speed * TUNING.lead).clamp(-0.10, 0.10);
            let offset = (p + lead).clamp(0.0, 1.0) - centre(self.goal);
            if offset.abs() > safe {
                let old = self.goal;
                self.goal = if clicked {
                    Self::compose(p)
                } else {
                    (old + (offset - offset.signum() * safe) / full).clamp(0.0, 1.0)
                };
                moving = (self.goal - old).abs() > 0.001 && self.speed.abs() > 0.12;
            }
            let distance = (p - centre(self.pivot.value)).abs() * TUNING.scale;
            urgency = ease((distance - TUNING.safe_zone) / 0.23);
        } else {
            self.speed = 0.0;
        }
        self.previous = point;
        let rate = TUNING.pan + (TUNING.edge_pan - TUNING.pan) * urgency;
        let start = self.pivot.value;
        // Limit the initial acceleration of a long cross-screen retarget.
        let target = start + (self.goal - start).clamp(-0.42, 0.42);
        self.pivot.advance(target, rate, dt);
        if let Some(p) = point.filter(|_| crop > 0.001) {
            // Soft edge guard: catch a fast sweep before it leaves the shot.
            // Bound the correction so a cursor teleport cannot cut the camera.
            let rel = (p - 0.5 - (self.pivot.value - 0.5) * crop) / (1.0 - crop);
            let spill = (rel.abs() - 0.38).max(0.0);
            let push = spill - 0.10 * (1.0 - (-spill / 0.10).exp());
            self.pivot.value += rel.signum() * push.min(1.25 * dt) * (1.0 - crop) / crop;
        }
        self.pivot.confine();
        moving
    }
}

struct Shot {
    x: Axis,
    y: Axis,
    lens: Spring,
    last: Duration,
    age: f32,
    hold: f32,
}

impl Shot {
    fn new(point: Point, now: Duration) -> Self {
        Self {
            x: Axis::new(point.0),
            y: Axis::new(point.1),
            lens: Spring::default(),
            last: now,
            age: 0.0,
            hold: TUNING.hold,
        }
    }

    fn step(&mut self, mouse: Option<Point>, click: Option<Point>, now: Duration) -> Option<f32> {
        let dt = now.saturating_sub(self.last).as_secs_f32();
        self.last = now;
        // Split an interval that straddles release. This is important for
        // low-rate GIFs and frames that missed a deadline during recording.
        let held = (self.hold - self.age).clamp(0.0, dt);
        self.lens.advance(1.0, TUNING.push_in, held);
        self.lens.advance(0.0, TUNING.pull_back, dt - held);
        self.lens.confine();
        self.age += dt;
        if self.age > self.hold && self.lens.value < 0.0001 {
            return None;
        }
        if click.is_some() {
            self.age = 0.0;
            self.hold = TUNING.hold;
        }
        // Interpolate apparent magnification in log space, not crop width.
        let crop = 1.0 - TUNING.scale.powf(-self.lens.value);
        // During pullback let the existing pan settle rather than starting a
        // second, opposing sweep. A new click immediately reopens tracking.
        let point = click.or(mouse).filter(|_| self.age <= self.hold);
        let pan_x = self.x.follow(point.map(|p| p.0), click.is_some(), crop, dt);
        let pan_y = self.y.follow(point.map(|p| p.1), click.is_some(), crop, dt);
        if (pan_x || pan_y) && self.age < self.hold {
            // Finish an in-progress pan before pulling back. Ordinary pointer
            // jitter cannot keep the recording zoomed indefinitely.
            self.hold = self.hold.max(self.age + 0.55).min(TUNING.max_hold);
        }
        Some(crop)
    }
}

#[derive(Default)]
pub(super) struct Framing(Option<Shot>);

impl Framing {
    pub(super) fn sample(
        &mut self,
        size: Point,
        mouse: Option<Point>,
        click: Option<Point>,
        now: Duration,
    ) -> Option<View> {
        let normalise = |(x, y): Point| {
            (
                (x / size.0.max(1.0)).clamp(0.0, 1.0),
                (y / size.1.max(1.0)).clamp(0.0, 1.0),
            )
        };
        let click = click.map(normalise);
        if let Some(shot) = &mut self.0 {
            if let Some(crop) = shot.step(mouse.map(normalise), click, now) {
                return Some(View {
                    pivot: (shot.x.pivot.value * size.0, shot.y.pivot.value * size.1),
                    crop,
                });
            }
            self.0 = None;
        }
        self.0 = Some(Shot::new(click?, now));
        Some(View::default())
    }
}
