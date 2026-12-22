//! Consume the input worker's individual samples, not just the last cursor
//! position in each encoded frame. No trajectory or video lookahead is needed.
use super::{Instant, Point, INTERVAL};
use crate::capture::live::motion::{ease, Spring, TUNING};

pub(super) struct Pointer {
    x: Spring,
    y: Spring,
    last: Point,
    at: Instant,
    speed: f32,
    activity: f32,
    displayed: Point,
}

impl Pointer {
    pub(super) fn new(raw: Point, at: Instant) -> Self {
        Self {
            x: Spring::at(raw.0),
            y: Spring::at(raw.1),
            last: raw,
            at,
            speed: 0.0,
            activity: 0.0,
            displayed: raw,
        }
    }

    pub(super) fn sample(&mut self, now: Instant) -> Point {
        // The 5 ms input timer and the video clock are not phase locked. Sample
        // between polls instead of producing alternating 3/4-poll steps at 60 Hz.
        let phase = now.saturating_duration_since(self.at).min(INTERVAL);
        let lead = phase.as_secs_f32() + self.activity * INTERVAL.as_secs_f32();
        let read = |axis: &Spring, previous: f32, target: f32| {
            // No overshoot, and no backwards hop as the velocity lead decays.
            (axis.value + axis.velocity * lead).clamp(previous.min(target), previous.max(target))
        };
        self.displayed = (
            read(&self.x, self.displayed.0, self.last.0),
            read(&self.y, self.displayed.1, self.last.1),
        );
        self.displayed
    }

    pub(super) fn track(&mut self, raw: Point, at: Instant, long_edge: f32) {
        let dt = at.saturating_duration_since(self.at).as_secs_f32();
        if dt > 0.12 {
            *self = Self::new(raw, at);
            return;
        }
        if dt <= 0.0 {
            return;
        }
        // Normalise by the selection, not the encoded resolution. Fine motion
        // filters hand jitter; a flick increases bandwidth before a lag builds.
        let speed = (raw.0 - self.last.0).hypot(raw.1 - self.last.1) / (dt * long_edge);
        self.speed += (speed.min(3.0) - self.speed) * (1.0 - (-dt / 0.025).exp());
        let gap = (raw.0 - self.x.value).hypot(raw.1 - self.y.value) / long_edge;
        self.activity = ease((self.speed / 0.85).max(gap / 0.012));
        let rate =
            TUNING.pointer_slow + self.activity * (TUNING.pointer_fast - TUNING.pointer_slow);
        let follow = |axis: &mut Spring, target: f32| {
            let delta = target - axis.value;
            // A fast reversal must not keep drawing in the old direction.
            if delta * axis.velocity < 0.0 {
                axis.velocity = 0.0;
            }
            axis.advance(target, rate, dt);
            let left = target - axis.value;
            if left * delta <= 0.0 || left.abs() < 0.055 {
                *axis = Spring::at(target);
            }
        };
        follow(&mut self.x, raw.0);
        follow(&mut self.y, raw.1);
        self.last = raw;
        self.at = at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn filters_small_noise_but_tracks_a_sweep_and_stops_without_overshoot() {
        let start = Instant::now();
        let mut pointer = Pointer::new((100., 200.), start);
        let time = |n: u32| start + INTERVAL * n;
        pointer.track((101., 200.), time(1), 3840.);
        assert!((100.0..100.3).contains(&pointer.sample(time(1)).0));
        let mut last = 100.0;
        for n in 2..=100 {
            let x = 100.0 + n.min(40) as f32 * 25.0;
            pointer.track((x, 200.), time(n), 3840.);
            let (shown, y) = pointer.sample(time(n) + Duration::from_millis(2));
            assert!((last..=x).contains(&shown));
            assert_eq!(y, 200.);
            if n == 40 {
                assert!(x - shown < 50.);
            }
            last = shown;
        }
        assert_eq!(last, 1100.);
    }

    #[test]
    fn sampling_between_polls_never_predicts_past_the_last_measurement() {
        let start = Instant::now();
        let mut pointer = Pointer::new((0., 0.), start);
        pointer.track((30., 0.), start + INTERVAL, 1920.);
        let a = pointer.sample(start + INTERVAL).0;
        let b = pointer.sample(start + Duration::from_millis(8)).0;
        assert!(a < b && b <= 30.);
        let later = start + Duration::from_millis(250);
        pointer.track((10., 20.), later, 1920.);
        assert_eq!(pointer.sample(later), (10., 20.));
    }
}
