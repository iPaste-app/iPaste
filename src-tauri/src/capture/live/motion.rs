//! Motion parameters shared with the interactive preview. Times are seconds;
//! response rates are angular frequencies, not per-frame interpolation factors.
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Tuning {
    pub(super) scale: f32,
    pub(super) push_in: f32,
    pub(super) pull_back: f32,
    pub(super) hold: f32,
    pub(super) max_hold: f32,
    pub(super) safe_zone: f32,
    pub(super) pan: f32,
    pub(super) edge_pan: f32,
    pub(super) lead: f32,
    pub(super) pointer_slow: f32,
    pub(super) pointer_fast: f32,
}

pub(super) static TUNING: LazyLock<Tuning> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../src/capture/recording/motion.json"
    ))
    .expect("invalid built-in recording motion parameters")
});

#[derive(Default)]
pub(super) struct Spring {
    pub(super) value: f32,
    pub(super) velocity: f32,
}

impl Spring {
    pub(super) fn at(value: f32) -> Self {
        Self {
            value,
            velocity: 0.0,
        }
    }

    // Exact solution of a critically damped spring for a constant target. A new
    // destination keeps the current velocity, including when reversing a zoom.
    pub(super) fn advance(&mut self, target: f32, rate: f32, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let offset = self.value - target;
        let slope = self.velocity + rate * offset;
        let decay = (-rate * dt).exp();
        self.value = target + (offset + slope * dt) * decay;
        self.velocity = (self.velocity - rate * slope * dt) * decay;
    }

    pub(super) fn confine(&mut self) {
        if !(0.0..=1.0).contains(&self.value) {
            *self = Self::at(self.value.clamp(0.0, 1.0));
        }
    }
}

pub(super) fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
