//! Three bounded stages: display sampling, composition, and native encoding.
//! Only the acquisition thread owns the clock and accepts UI commands.
mod pipeline;
mod rate;
mod source;

use super::{
    err, input::Tracker, options::Config, recording::Completed, Action, Clock, Rect, WebviewWindow,
};
use pipeline::Pipeline;
use source::Source;
use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender},
    thread,
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(3);

type Request = (Action, WebviewWindow, SyncSender<Reply>);
type Reply = Result<Progress, String>;

// Service times in milliseconds, excluding time spent waiting in the queues.
// For asynchronous encoders this includes conversion and submission/backpressure,
// not GPU execution time. The stages overlap, so these numbers are not additive.
#[derive(Clone, Copy, Default, serde::Serialize)]
pub(super) struct FrameMs {
    capture: f32,
    compose: f32,
    encode: f32,
}

pub(super) struct Progress {
    pub(super) elapsed: Duration,
    pub(super) fps: Option<f32>,
    pub(super) frame_ms: Option<FrameMs>,
    pub(super) paused: bool,
    pub(super) limited: bool,
    pub(super) file: Option<Completed>,
}

pub(super) struct Worker {
    commands: SyncSender<Request>,
    abort: CancellationToken,
}

impl Worker {
    pub(super) fn new(
        area: Rect,
        config: Config,
        abort: CancellationToken,
    ) -> Result<Self, String> {
        let (commands, requests) = mpsc::sync_channel(1);
        let pipeline = Pipeline::open(area, &config, &abort)?;
        let worker_abort = abort.clone();
        thread::Builder::new()
            .name("capture-recording".into())
            .spawn(move || Recorder::new(area, config, pipeline, worker_abort).run(requests))
            .map_err(err)?;
        Ok(Self { commands, abort })
    }

    pub(super) fn step(&self, action: Action, window: &WebviewWindow) -> Reply {
        let (respond, reply) = mpsc::sync_channel(1);
        self.commands
            .try_send((action, window.clone(), respond))
            .map_err(|_| "encoder")?;
        // A native driver can stop responding. Cancellation and the input
        // sampler must not be blocked behind that driver or a late response.
        let timeout = Duration::from_secs(if action == Action::Stop { 40 } else { 12 });
        let start = Instant::now();
        while !self.abort.is_cancelled() && start.elapsed() < timeout {
            match reply.recv_timeout(Duration::from_millis(65)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.abort.cancel();
        Err("encoder".into())
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Never join on the UI thread; it may be servicing a geometry query.
        self.abort.cancel();
    }
}

struct Recorder {
    area: Rect,
    config: Config,
    pipeline: Pipeline,
    clock: Clock,
    source: Option<Source>,
    tracker: Option<Tracker>,
    started: bool,
    next: Instant,
    period: Duration,
    abort: CancellationToken,
}

impl Recorder {
    fn new(area: Rect, config: Config, pipeline: Pipeline, abort: CancellationToken) -> Self {
        Self {
            area,
            clock: Clock::default(),
            source: None,
            tracker: None,
            started: false,
            next: Instant::now(),
            period: Duration::from_secs_f64(1.0 / f64::from(config.fps)),
            config,
            pipeline,
            abort,
        }
    }

    fn pause(&mut self) {
        self.clock.pause(Instant::now());
        if let Some(tracker) = &mut self.tracker {
            tracker.pause();
        }
        self.source.take();
    }

    fn begin(&mut self, window: &WebviewWindow) -> Result<(), String> {
        // No desktop reads or input polling during setup, countdown or pause.
        self.source = Some(Source::open(window, self.area, &self.config)?);
        if let Some(tracker) = &mut self.tracker {
            tracker.resume().map_err(|_| "input")?;
        } else if self.config.effects.needs_input() {
            self.tracker = Some(
                Tracker::new(self.area, &self.config.effects, self.abort.clone())
                    .map_err(|_| "input")?,
            );
        }
        self.next = Instant::now();
        self.capture()
    }

    fn capture(&mut self) -> Result<(), String> {
        if !self.pipeline.available()? {
            return Ok(());
        }
        let start = Instant::now();
        let image = self
            .source
            .as_mut()
            .ok_or("inactive")?
            .read(self.pipeline.spare())?;
        // Sample mouse input on the capture thread, never at the later point
        // when the compositor/encoder works through its small backlog.
        let input = self.tracker.as_mut().map(Tracker::sample);
        let first = self.clock.since.is_none();
        let now = if first { Instant::now() } else { start };
        let at = self.clock.elapsed(now);
        self.pipeline
            .submit(image, at, input, first, start.elapsed())?;
        self.clock.accumulated = at;
        self.clock.since = Some(now);
        self.started = true;
        self.next = next_frame(if first { now } else { self.next }, now, self.period);
        Ok(())
    }

    fn run(mut self, requests: Receiver<Request>) {
        let mut heartbeat = Instant::now();
        let mut failure = None;
        while !self.abort.is_cancelled() {
            let (action, window, results) = if self.source.is_some() {
                match requests.recv_timeout(self.next.saturating_duration_since(Instant::now())) {
                    Ok(request) => request,
                    Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {
                        if self.abort.is_cancelled() {
                            break;
                        }
                        if heartbeat.elapsed() >= HEARTBEAT_TIMEOUT {
                            failure = Some("interrupted".into());
                        } else if let Err(error) = self.capture() {
                            if error == "encoder" {
                                break;
                            }
                            failure = Some(error);
                        }
                        if self.pipeline.limited || failure.is_some() {
                            self.pause();
                        }
                        continue;
                    }
                }
            } else {
                let Ok(request) = requests.recv() else { break };
                request
            };
            if self.abort.is_cancelled() || self.pipeline.poll().is_err() {
                break;
            }
            heartbeat = Instant::now();
            if action == Action::Sample {
                if let Some(error) = failure.take() {
                    if results.send(Err(error)).is_err() {
                        break;
                    }
                    continue;
                }
            }
            if !self.pipeline.limited {
                if (action == Action::Sample && !self.started)
                    || (action == Action::Resume && self.source.is_none())
                {
                    failure = None;
                    if let Err(error) = self.begin(&window) {
                        self.pause();
                        if error == "encoder" || results.send(Err(error)).is_err() {
                            break;
                        }
                        continue;
                    }
                } else if action == Action::Pause {
                    self.pause();
                }
            }
            let elapsed = self.clock.elapsed(Instant::now());
            let fps = self.pipeline.fps(elapsed);
            let mut progress = Progress {
                elapsed,
                fps,
                frame_ms: fps.and_then(|_| self.pipeline.frame_ms()),
                paused: self.source.is_none(),
                limited: self.pipeline.limited,
                file: None,
            };
            if action == Action::Stop || self.pipeline.limited {
                self.pause();
                progress.paused = true;
                progress.frame_ms = None;
                progress.elapsed = self.clock.accumulated;
                let result =
                    self.pipeline
                        .finish(progress.elapsed, &self.abort)
                        .map(|(file, fps)| {
                            progress.file = Some(file);
                            progress.fps = fps;
                            progress
                        });
                let _ = results.send(result);
                return;
            }
            if results.send(Ok(progress)).is_err() {
                break;
            }
        }
        self.pause();
        self.abort.cancel();
    }
}

// Keep the original phase for ordinary scheduler jitter. When a deadline is
// missed badly, restart from the actual sample instead of a catch-up burst.
fn next_frame(due: Instant, sampled: Instant, period: Duration) -> Instant {
    if sampled.saturating_duration_since(due) >= period / 2 {
        sampled + period
    } else {
        due + period
    }
}

#[cfg(test)]
#[test]
fn pacing_absorbs_small_jitter_but_does_not_duplicate_missed_frames() {
    let start = Instant::now();
    let period = Duration::from_secs_f64(1.0 / 60.0);
    assert_eq!(
        next_frame(start, start + Duration::from_millis(1), period),
        start + period
    );
    let slow = start + Duration::from_millis(175);
    assert_eq!(next_frame(start, slow, period), slow + period);
}
