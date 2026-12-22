//! Bounded, pull-driven read-ahead for scrolling. The compositor keeps moving
//! while the previous overlap is being located and the HUD is being painted.
use super::super::desktop;
use super::{bar, err, Rect, RgbaImage, WebviewWindow};
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const PERIOD: Duration = Duration::from_millis(28);
const BUFFER_BYTES: usize = 40 * 1024 * 1024;
type Frame = Result<RgbaImage, String>;

pub(super) fn read(window: &WebviewWindow, area: Rect, cursor: bool) -> Frame {
    read_checked(window, area, || desktop::capture(area, cursor))
}

pub(super) fn read_live(window: &WebviewWindow, area: Rect, cursor: bool) -> Frame {
    read_checked(window, area, || desktop::live_frame(area, cursor))
}

fn read_checked(window: &WebviewWindow, area: Rect, grab: impl FnOnce() -> Frame) -> Frame {
    bar::check(window, area)?;
    let image = grab()?;
    if image.dimensions() != (area.width, area.height) {
        return Err("display".into());
    }
    Ok(image)
}

pub(super) struct Feed {
    request: Option<SyncSender<WebviewWindow>>,
    frames: Receiver<Frame>,
    pending: usize,
    capacity: usize,
    closing: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Feed {
    pub(super) fn new(area: Rect) -> Result<Self, String> {
        // Count queued and in-progress reads together. A large selection must
        // not get a four-frame 4K queue. No new permits without a renderer pull.
        let bytes = area.width as usize * area.height as usize * 4;
        let capacity = (BUFFER_BYTES / bytes).clamp(1, 4);
        let (request, requests) = mpsc::sync_channel(capacity);
        let (output, frames) = mpsc::sync_channel(capacity);
        let closing = Arc::new(AtomicBool::new(false));
        let stop = closing.clone();
        let worker = thread::Builder::new()
            .name("scroll-frames".into())
            .spawn(move || {
                let mut next = Instant::now();
                while let Ok(window) = requests.recv() {
                    while !stop.load(Ordering::Acquire) && Instant::now() < next {
                        thread::park_timeout(next.saturating_duration_since(Instant::now()));
                    }
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    next = Instant::now() + PERIOD;
                    let frame = read_live(&window, area, false);
                    let failed = frame.is_err();
                    if output.send(frame).is_err() || failed {
                        break;
                    }
                }
            })
            .map_err(err)?;
        Ok(Self {
            request: Some(request),
            frames,
            pending: 0,
            capacity,
            closing,
            worker: Some(worker),
        })
    }

    fn fill(&mut self, window: &WebviewWindow) -> Result<(), String> {
        while self.pending < self.capacity {
            self.request
                .as_ref()
                .unwrap()
                .send(window.clone())
                .map_err(err)?;
            self.pending += 1;
        }
        Ok(())
    }

    pub(super) fn pull(&mut self, window: &WebviewWindow) -> Result<Vec<RgbaImage>, String> {
        // Wait for one, take every other completed frame in order, then give
        // the reader back its permits *before* doing any registration work.
        if self.pending == 0 {
            self.fill(window)?;
        }
        let first = self.frames.recv().map_err(err)??;
        let mut batch = vec![first];
        for frame in self.frames.try_iter() {
            batch.push(frame?);
        }
        self.pending -= batch.len();
        self.fill(window)?;
        Ok(batch)
    }

    // Called on a blocking worker, never from a UI-thread destructor. Drain
    // completed reads on finish, discard them on undo, cancel or failure.
    pub(super) fn stop(mut self) -> Vec<Frame> {
        self.shutdown();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        self.frames.try_iter().collect()
    }

    fn shutdown(&mut self) {
        self.closing.store(true, Ordering::Release);
        self.request.take();
        if let Some(worker) = &self.worker {
            worker.thread().unpark();
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        // The UI thread may be tearing down a window while read() awaits a
        // geometry query on that same thread. Signal only on implicit drop.
        self.shutdown();
    }
}
