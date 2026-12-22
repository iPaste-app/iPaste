//! One short-lived input worker per active recording segment, independent of
//! frame encoding. Native handles never leave the thread that installed them.
#[cfg(target_os = "macos")]
#[path = "input/macos.rs"]
mod platform;
#[cfg(windows)]
#[path = "input/windows.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "input/x11.rs"]
mod platform;
mod pointer;

use super::{options::Effects, Rect};
use pointer::Pointer;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

const INTERVAL: Duration = Duration::from_millis(5);
const MAX_CLICKS: usize = 64;
const HINT_TTL: Duration = Duration::from_millis(600);
type Point = (f32, f32);
type Click = (f32, f32, u8);

// Only these five combinations have a representation in the sampler.
#[cfg(target_os = "macos")]
const LABELS: [&str; 5] = ["Cmd+C", "Cmd+V", "Cmd+Z", "Cmd+S", "Cmd+Tab"];
#[cfg(not(target_os = "macos"))]
const LABELS: [&str; 5] = ["Ctrl+C", "Ctrl+V", "Ctrl+Z", "Ctrl+S", "Alt+Tab"];
type Chords = [bool; LABELS.len()];

#[derive(Default)]
pub(super) struct Snapshot {
    // The camera needs an unfiltered target. Feeding it the smoothed pointer
    // would put two independent low-pass filters in series.
    pub(super) position: Option<(f32, f32)>,
    pub(super) filtered: Option<Point>,
    pub(super) clicks: Vec<(f32, f32, u8)>,
    pub(super) shortcut: Option<String>,
}

pub(super) struct Tracker {
    area: Rect,
    keys: bool,
    smooth: bool,
    abort: CancellationToken,
    active: Option<Running>,
}

impl Tracker {
    pub(super) fn new(
        area: super::Rect,
        effects: &Effects,
        abort: CancellationToken,
    ) -> Result<Self, String> {
        if area.width == 0 || area.height == 0 {
            return Err("area".into());
        }
        let keys = effects.keys;
        let smooth = effects.smooth && effects.mouse != "system";
        Ok(Self {
            area,
            keys,
            smooth,
            active: Some(Running::start(area, keys, smooth, abort.clone())?),
            abort,
        })
    }

    pub(super) fn sample(&mut self) -> Snapshot {
        let Some(active) = &self.active else {
            return Snapshot::default();
        };
        let clicks: Vec<_> = active.clicks.try_iter().take(MAX_CLICKS).collect();
        let (position, filtered, hint) = {
            let Ok(mut latest) = active.shared.latest.lock() else {
                return Snapshot::default();
            };
            // The click hotspot wins on its frame. Reseed on the next poll so
            // a late filter sample can't pull the cursor back after a click.
            if !clicks.is_empty() {
                latest.pointer = None;
            }
            (
                latest.position,
                latest
                    .pointer
                    .as_mut()
                    .map(|cursor| cursor.sample(Instant::now())),
                latest.hint.take(),
            )
        };
        Snapshot {
            position,
            filtered,
            clicks,
            shortcut: hint
                .filter(|(_, at)| at.elapsed() < HINT_TTL)
                .map(|(label, _)| label.to_owned()),
        }
    }

    pub(super) fn pause(&mut self) {
        let Some(active) = self.active.take() else {
            return;
        };
        active.shared.stop.store(true, Ordering::Release);
        drop(active.clicks);
        #[cfg(target_os = "linux")]
        let _ = active.socket.shutdown(std::net::Shutdown::Both);
        #[cfg(not(windows))]
        active.worker.thread().unpark();
        let _ = active.worker.join();
    }

    pub(super) fn resume(&mut self) -> Result<(), String> {
        if self.active.is_none() {
            // Retain the paused clip if the input session cannot be reopened.
            self.active = Some(Running::start(
                self.area,
                self.keys,
                self.smooth,
                self.abort.clone(),
            )?);
        }
        Ok(())
    }
}

impl Drop for Tracker {
    fn drop(&mut self) {
        self.pause();
    }
}

struct Running {
    worker: JoinHandle<()>,
    shared: Arc<Shared>,
    clicks: Receiver<Click>,
    #[cfg(target_os = "linux")]
    socket: std::os::unix::net::UnixStream,
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    latest: Mutex<Latest>,
}

#[derive(Default)]
struct Latest {
    position: Option<Point>,
    pointer: Option<Pointer>,
    hint: Option<(&'static str, Instant)>,
}

impl Running {
    fn start(
        area: Rect,
        keys: bool,
        smooth: bool,
        abort: CancellationToken,
    ) -> Result<Self, String> {
        #[cfg(not(windows))]
        let mut source = platform::Source::open(keys)?;
        #[cfg(target_os = "linux")]
        let socket = source.interrupt_handle()?;

        let shared = Arc::new(Shared::default());
        let (send, clicks) = mpsc::sync_channel(MAX_CLICKS);
        let mut sampler = Sampler {
            area,
            keys,
            smooth,
            send,
            shared: shared.clone(),
            buttons: [false; 3],
            chords: Chords::default(),
        };
        let (ready, started) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("capture-input".into())
            .spawn(move || {
                if abort.is_cancelled() {
                    return;
                }
                #[cfg(windows)]
                let mut source = platform::Source::install(area, sampler.send.clone());
                source.poll(&mut sampler);
                if ready.send(()).is_err() {
                    return;
                }
                loop {
                    #[cfg(windows)]
                    platform::pump();
                    #[cfg(not(windows))]
                    thread::park_timeout(INTERVAL);
                    if abort.is_cancelled() || sampler.shared.stop.load(Ordering::Acquire) {
                        break;
                    }
                    source.poll(&mut sampler);
                }
            })
            .map_err(|e| e.to_string())?;
        started.recv().map_err(|_| "Input worker unavailable")?;
        Ok(Self {
            worker,
            shared,
            clicks,
            #[cfg(target_os = "linux")]
            socket,
        })
    }
}

fn relative(area: Rect, x: i32, y: i32) -> Option<Point> {
    let x = i64::from(x) - i64::from(area.x);
    let y = i64::from(y) - i64::from(area.y);
    ((0..i64::from(area.width)).contains(&x) && (0..i64::from(area.height)).contains(&y))
        .then_some((x as f32, y as f32))
}

struct Sampler {
    area: Rect,
    keys: bool,
    smooth: bool,
    send: SyncSender<Click>,
    shared: Arc<Shared>,
    buttons: [bool; 3],
    chords: Chords,
}

impl Sampler {
    fn update(
        &mut self,
        position: Option<Point>,
        buttons: [bool; 3],
        probe: impl FnOnce() -> Chords,
    ) {
        if self.shared.stop.load(Ordering::Acquire) {
            return;
        }
        // Never probe key states outside the selection or without opt-in.
        let chords = if self.keys && position.is_some() {
            probe()
        } else {
            Chords::default()
        };
        // Never stall the mouse message pump behind a preempted frame reader.
        let Ok(mut latest) = self.shared.latest.try_lock() else {
            return;
        };
        if position.is_none() || latest.hint.is_some_and(|(_, at)| at.elapsed() >= HINT_TTL) {
            latest.hint = None;
        }
        // Seed on start, resume and re-entry: dragging into the area or holding
        // a chord through a pause is not a new press.
        if let (Some(_), Some((x, y))) = (latest.position, position) {
            for (i, down) in buttons.iter().enumerate() {
                if *down && !self.buttons[i] {
                    let _ = self.send.try_send((x, y, i as u8));
                }
            }
            if let Some(i) = (0..LABELS.len()).find(|&i| chords[i] && !self.chords[i]) {
                latest.hint = Some((LABELS[i], Instant::now()));
            }
        }
        self.buttons = buttons;
        self.chords = chords;
        latest.position = position;
        if self.smooth {
            if let Some(raw) = position {
                let now = Instant::now();
                let edge = self.area.width.max(self.area.height) as f32;
                if let Some(pointer) = &mut latest.pointer {
                    pointer.track(raw, now, edge);
                } else {
                    latest.pointer = Some(Pointer::new(raw, now));
                }
            } else {
                latest.pointer = None;
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    pub(super) struct Source;
    impl Source {
        pub(super) fn open(_: bool) -> Result<Self, String> {
            Err("Desktop input unavailable".into())
        }
        pub(super) fn poll(&mut self, _: &mut super::Sampler) {}
    }
}
