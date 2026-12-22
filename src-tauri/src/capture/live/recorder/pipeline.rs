//! The acquisition thread is the sole producer. Give it back one credit only
//! when the encoder has accepted a frame, not when a queue happens to empty.
//! This bounds *both* queues together, including work in progress.
use super::super::{
    effects::Painter,
    err,
    input::Snapshot,
    options::{Config, Format},
    recording::{Completed, Writer},
    resize::Resizer,
    Rect,
};
use super::{rate::Rate, FrameMs};
use image::RgbaImage;
use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError},
    thread,
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

const QUEUE_BUDGET: usize = 96 * 1024 * 1024;
const ENCODER: &str = "encoder";

fn depth(area: Rect) -> usize {
    let bytes = area.width as usize * area.height as usize * 4;
    (QUEUE_BUDGET / bytes).clamp(1, 4)
}

struct Frame {
    image: RgbaImage,
    at: Duration,
    ms: FrameMs,
}
struct Capture {
    frame: Frame,
    input: Option<Snapshot>,
    reset: bool,
}
enum Job<T> {
    Frame(T),
    Finish(Duration),
}
enum Receipt {
    Accepted {
        at: Duration,
        full: bool,
        ms: FrameMs,
    },
    Finished(Completed),
}

pub(super) struct Pipeline {
    queue: SyncSender<Job<Capture>>,
    receipts: Receiver<Receipt>,
    buffers: Receiver<RgbaImage>,
    capacity: usize,
    pending: usize,
    last_progress: Instant,
    rate: Option<Rate>,
    pub(super) limited: bool,
}

impl Pipeline {
    pub(super) fn open(
        area: Rect,
        config: &Config,
        abort: &CancellationToken,
    ) -> Result<Self, String> {
        let capacity = depth(area);
        // One additional packet for Finish. Control messages never queue behind
        // frame buffers, and Finalize cannot overtake a buffered frame.
        let (queue, raw) = mpsc::sync_channel(capacity + 1);
        let (rendered, images) = mpsc::sync_channel(capacity + 1);
        let (reply, receipts) = mpsc::sync_channel(capacity + 1);
        let (recycle, buffers) = mpsc::sync_channel(capacity);
        let (resized, spares) = mpsc::sync_channel(capacity);
        let resizer = Resizer::new((area.width, area.height), (config.width, config.height));
        let output_pool = if resizer.scaled() {
            Some(resized)
        } else if cfg!(windows) {
            Some(recycle.clone())
        } else {
            None
        };
        let compositor = Compositor::new(area, config, resizer, recycle, spares);
        let stop = abort.clone();
        thread::Builder::new()
            .name("capture-compose".into())
            .spawn(move || compositor.run(raw, rendered, stop))
            .map_err(err)?;

        // The writer, platform interfaces and every native sample remain on
        // this thread from open through finalization, including on errors.
        let (ready, initialized) = mpsc::sync_channel(1);
        let stop = abort.clone();
        let mp4 = config.format == Format::Mp4;
        let settings = config.clone();
        thread::Builder::new()
            .name("capture-encode".into())
            .spawn(move || {
                let Ok(writer) = Writer::open(&settings) else {
                    return;
                };
                if ready.send(()).is_ok() {
                    encode(writer, images, reply, output_pool, stop);
                }
            })
            .map_err(err)?;
        initialized
            .recv_timeout(Duration::from_secs(12))
            .map_err(|_| ENCODER)?;
        Ok(Self {
            queue,
            receipts,
            buffers,
            capacity,
            pending: 0,
            last_progress: Instant::now(),
            rate: mp4.then(Rate::default),
            limited: false,
        })
    }

    fn accept(&mut self, receipt: Receipt) -> Result<(), String> {
        let Receipt::Accepted { at, full, ms } = receipt else {
            return Err(ENCODER.into());
        };
        self.pending -= 1;
        self.last_progress = Instant::now();
        self.limited |= full;
        if let Some(rate) = &mut self.rate {
            rate.accept(at, ms);
        }
        Ok(())
    }

    pub(super) fn poll(&mut self) -> Result<(), String> {
        while self.pending > 0 && !self.limited {
            match self.receipts.try_recv() {
                Ok(receipt) => self.accept(receipt)?,
                Err(TryRecvError::Empty)
                    if self.last_progress.elapsed() < Duration::from_secs(12) =>
                {
                    break
                }
                Err(_) => return Err(ENCODER.into()),
            }
        }
        Ok(())
    }

    pub(super) fn available(&mut self) -> Result<bool, String> {
        self.poll()?;
        if !self.limited && self.pending == self.capacity {
            // Stay interruptible for Pause/Stop/Cancel on slow encoders. Do
            // not acquire stale frames, or consume input, while out of credit.
            match self.receipts.recv_timeout(Duration::from_millis(4)) {
                Ok(receipt) => self.accept(receipt)?,
                Err(RecvTimeoutError::Timeout) => return Ok(false),
                Err(RecvTimeoutError::Disconnected) => return Err(ENCODER.into()),
            }
        }
        Ok(!self.limited)
    }

    pub(super) fn spare(&self) -> Option<RgbaImage> {
        self.buffers.try_recv().ok()
    }

    pub(super) fn submit(
        &mut self,
        image: RgbaImage,
        at: Duration,
        input: Option<Snapshot>,
        reset: bool,
        capture_time: Duration,
    ) -> Result<(), String> {
        debug_assert!(self.pending < self.capacity);
        let ms = FrameMs {
            capture: capture_time.as_secs_f32() * 1000.,
            ..FrameMs::default()
        };
        self.queue
            .try_send(Job::Frame(Capture {
                frame: Frame { image, at, ms },
                input,
                reset,
            }))
            .map_err(|_| ENCODER)?;
        if self.pending == 0 {
            self.last_progress = Instant::now();
        }
        self.pending += 1;
        Ok(())
    }

    pub(super) fn fps(&self, elapsed: Duration) -> Option<f32> {
        self.rate.as_ref()?.recent(elapsed)
    }

    pub(super) fn frame_ms(&self) -> Option<FrameMs> {
        self.rate.as_ref()?.frame_ms()
    }

    pub(super) fn finish(
        mut self,
        elapsed: Duration,
        abort: &CancellationToken,
    ) -> Result<(Completed, Option<f32>), String> {
        self.queue
            .try_send(Job::Finish(elapsed))
            .map_err(|_| ENCODER)?;
        while !abort.is_cancelled() {
            match self.receipts.recv_timeout(Duration::from_millis(65)) {
                Ok(Receipt::Finished(file)) => {
                    let average = self.rate.as_ref().and_then(|rate| rate.average(elapsed));
                    return Ok((file, average));
                }
                Ok(frame) => self.accept(frame)?,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        Err(ENCODER.into())
    }
}

struct Compositor {
    resizer: Resizer,
    painter: Painter,
    recycle: SyncSender<RgbaImage>,
    spares: Receiver<RgbaImage>,
    scale: (f32, f32),
}

impl Compositor {
    fn new(
        area: Rect,
        config: &Config,
        resizer: Resizer,
        recycle: SyncSender<RgbaImage>,
        spares: Receiver<RgbaImage>,
    ) -> Self {
        let ratio = if resizer.scaled() {
            config.width.max(config.height) as f32 / area.width.max(area.height) as f32
        } else {
            1.0
        };
        Self {
            resizer,
            recycle,
            spares,
            painter: Painter::new(config.effects.scaled(ratio)),
            scale: (
                config.width as f32 / area.width as f32,
                config.height as f32 / area.height as f32,
            ),
        }
    }

    fn render(&mut self, capture: Capture) -> Frame {
        let start = Instant::now();
        let Frame { image, at, mut ms } = capture.frame;
        if capture.reset {
            self.painter.reset();
        }
        let (mut image, original) = self.resizer.process(image, self.spares.try_recv().ok());
        if cfg!(windows) {
            if let Some(original) = original {
                let _ = self.recycle.try_send(original);
            }
        }
        if let Some(mut input) = capture.input {
            if self.resizer.scaled() {
                let (sx, sy) = self.scale;
                let scale = |(x, y)| (x * sx, y * sy);
                input.position = input.position.map(scale);
                input.filtered = input.filtered.map(scale);
                for (x, y, _) in &mut input.clicks {
                    *x *= sx;
                    *y *= sy;
                }
            }
            self.painter.paint(&mut image, input, at);
        }
        ms.compose = start.elapsed().as_secs_f32() * 1000.;
        Frame { image, at, ms }
    }

    fn run(
        mut self,
        raw: Receiver<Job<Capture>>,
        rendered: SyncSender<Job<Frame>>,
        abort: CancellationToken,
    ) {
        while let Ok(job) = raw.recv() {
            if abort.is_cancelled() {
                break;
            }
            let job = match job {
                Job::Frame(capture) => Job::Frame(self.render(capture)),
                Job::Finish(at) => {
                    let _ = rendered.send(Job::Finish(at));
                    break;
                }
            };
            if rendered.send(job).is_err() {
                break;
            }
        }
    }
}

fn encode(
    mut writer: Writer,
    images: Receiver<Job<Frame>>,
    reply: SyncSender<Receipt>,
    pool: Option<SyncSender<RgbaImage>>,
    abort: CancellationToken,
) {
    let mut full = false;
    while let Ok(job) = images.recv() {
        if abort.is_cancelled() {
            break;
        }
        match job {
            Job::Frame(_) if full => continue,
            Job::Frame(Frame { image, at, mut ms }) => {
                let start = Instant::now();
                let Ok((limited, spare)) = writer.push(image, at) else {
                    break;
                };
                ms.encode = start.elapsed().as_secs_f32() * 1000.;
                full = limited;
                if let (Some(pool), Some(image)) = (&pool, spare) {
                    let _ = pool.try_send(image);
                }
                if reply.send(Receipt::Accepted { at, full, ms }).is_err() {
                    break;
                }
            }
            Job::Finish(elapsed) => {
                if let Ok(file) = writer.finish(elapsed) {
                    let _ = reply.send(Receipt::Finished(file));
                }
                break;
            }
        }
    }
}

#[cfg(test)]
#[test]
fn queue_covers_both_stages_and_scales_down_for_large_frames() {
    let limit = |width, height| {
        depth(Rect {
            x: 0,
            y: 0,
            width,
            height,
        })
    };
    assert_eq!(limit(640, 480), 4);
    assert_eq!(limit(3840, 2160), 3);
    assert_eq!(limit(7680, 4320), 1);
}
