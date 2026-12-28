//! On-demand GDI reader. A short burst of stills can reuse one cleared DIB
//! (including a 4K + 1080p desktop) without retaining one per Tokio thread.
use super::{capture_cached, Rect, RgbaImage};
use std::{
    sync::{
        mpsc::{channel, Receiver, Sender},
        Mutex,
    },
    time::Duration,
};

type Output = Result<RgbaImage, String>;
struct Job {
    area: Rect,
    cursor: bool,
    reply: Sender<Output>,
}
static READER: Mutex<Option<Sender<Job>>> = Mutex::new(None);

pub(super) fn begin(area: Rect, cursor: bool) -> Option<Receiver<Output>> {
    let (reply, result) = channel();
    let mut job = Job {
        area,
        cursor,
        reply,
    };
    let mut reader = READER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(tx) = reader.as_ref() {
        match tx.send(job) {
            Ok(()) => return Some(result),
            Err(closed) => job = closed.0,
        }
    }
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("capture-still".into())
        .spawn(move || run(job, rx))
        .ok()?;
    *reader = Some(tx);
    Some(result)
}

fn run(mut job: Job, rx: Receiver<Job>) {
    loop {
        // No timer-driven screen reads. Only the cleared, thread-local surface
        // survives a request; ownership of all RGBA pixels goes to the caller.
        let _ = job
            .reply
            .send(capture_cached(job.area, job.cursor, 64 * 1024 * 1024, None));
        job = match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(next) => next,
            Err(_) => {
                // Serialize shutdown with send: a launch at the idle deadline
                // must either reach this worker or create a fresh one.
                let mut reader = READER.lock().unwrap_or_else(|e| e.into_inner());
                match rx.try_recv() {
                    Ok(next) => next,
                    Err(_) => {
                        *reader = None;
                        return;
                    }
                }
            }
        };
    }
}
