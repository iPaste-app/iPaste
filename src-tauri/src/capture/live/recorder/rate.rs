//! Measure successful MP4 submissions on the recorded timeline, not timer
//! ticks, renderer heartbeats or the nominal frame rate in the codec header.
use super::FrameMs;
use std::{collections::VecDeque, time::Duration};

struct Sample {
    at: Duration,
    ms: FrameMs,
}

#[derive(Default)]
pub(super) struct Rate {
    samples: VecDeque<Sample>,
    total: u64,
}

impl Rate {
    pub(super) fn accept(&mut self, at: Duration, ms: FrameMs) {
        self.total += 1;
        self.samples.push_back(Sample { at, ms });
        // Keep the timestamp immediately before the two-second window too.
        while self.samples.len() > 2
            && at.saturating_sub(self.samples[1].at) >= Duration::from_secs(2)
        {
            self.samples.pop_front();
        }
    }

    pub(super) fn frame_ms(&self) -> Option<FrameMs> {
        // The first submission only sets the pending frame. Skip that boundary
        // sample, just as recent() counts elapsed intervals rather than images.
        let count = self.samples.len().checked_sub(1)?;
        if count == 0 {
            return None;
        }
        let mut sum = FrameMs::default();
        for sample in self.samples.iter().skip(1) {
            sum.capture += sample.ms.capture;
            sum.compose += sample.ms.compose;
            sum.encode += sample.ms.encode;
        }
        Some(FrameMs {
            capture: sum.capture / count as f32,
            compose: sum.compose / count as f32,
            encode: sum.encode / count as f32,
        })
    }

    pub(super) fn recent(&self, elapsed: Duration) -> Option<f32> {
        let start = self.samples.front()?.at;
        let last = self.samples.back()?.at;
        // At time t[n], the MP4 writer has submitted n intervals up to t[n]
        // and is holding the current image for its duration. Ignore ordinary
        // queue latency, but never keep reporting 60 fps on a stalled device.
        let end = if elapsed.saturating_sub(last) > Duration::from_millis(250) {
            elapsed
        } else {
            last
        };
        let span = end.saturating_sub(start);
        if span < Duration::from_secs(1) {
            return None;
        }
        Some((self.samples.len() - 1) as f32 / span.as_secs_f32())
    }

    pub(super) fn average(&self, elapsed: Duration) -> Option<f32> {
        (self.total > 0 && elapsed >= Duration::from_secs(1))
            .then(|| self.total as f32 / elapsed.as_secs_f32())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_the_recorded_4k_sample_not_its_sixty_fps_target() {
        let mut rate = Rate::default();
        let length = Duration::from_micros(30_811_800);
        for n in 0..170 {
            rate.accept(length * n / 170, FrameMs::default());
        }
        assert!((rate.average(length).unwrap() - 5.51737).abs() < 0.001);
        assert!((rate.recent(length).unwrap() - 5.51737).abs() < 0.001);
    }

    #[test]
    fn recent_rate_follows_real_intervals_and_detects_a_stall() {
        let mut rate = Rate::default();
        for n in 0..=240 {
            rate.accept(Duration::from_secs(n) / 60, FrameMs::default());
        }
        assert!((rate.recent(Duration::from_secs(4)).unwrap() - 60.0).abs() < 0.01);
        assert_eq!(rate.recent(Duration::from_secs(6)), Some(30.0));
        for n in 1..=30 {
            rate.accept(
                Duration::from_secs(4) + Duration::from_secs(n) / 10,
                FrameMs {
                    capture: 9.,
                    compose: 2.,
                    encode: 99.,
                },
            );
        }
        assert_eq!(rate.recent(Duration::from_secs(7)), Some(10.0));
        let ms = rate.frame_ms().unwrap();
        assert_eq!((ms.capture, ms.compose, ms.encode), (9., 2., 99.));
    }
}
