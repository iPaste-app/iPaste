//! Window-scoped live capture. Scroll reads have bounded, pull-driven lookahead.
mod animation;
mod avi;
mod bar;
#[cfg(windows)]
mod curtain;
mod effects;
#[cfg(windows)]
mod escape;
mod feed;
pub(crate) mod ink;
mod input;
mod motion;
mod mp4;
mod options;
mod recorder;
mod recording;
mod resize;
mod scroll;

use super::{
    check_size,
    desktop::{layout, Rect},
    err, require_editor,
};
use image::RgbaImage;
use options::{Format, Plan};
use recording::Recording;
use scroll::Scroll;
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{async_runtime::spawn_blocking, ipc::Response, Manager, WebviewWindow};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    Scroll,
    Video,
    Gif,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Action {
    Sample,
    Pause,
    Resume,
    Undo,
    Stop,
}

// Localized by the same renderer as the action strip. Only Windows draws the
// in-place prompt in a native click-through surface.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Deserialize, Default)]
pub(crate) struct ScrollHints {
    scroll: String,
    missed: String,
    paused: String,
    limit: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    elapsed: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    fps: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    frame_ms: Option<recorder::FrameMs>,
    paused: bool,
    finished: bool,
    limited: bool,
    height: usize,
    viewport_top: usize,
    can_undo: bool,
    missed: bool,
    preview: Option<String>,
}

#[derive(Default)]
struct Clock {
    accumulated: Duration,
    since: Option<Instant>,
}

impl Clock {
    fn elapsed(&self, now: Instant) -> Duration {
        self.accumulated
            + self
                .since
                .map_or(Duration::ZERO, |start| now.saturating_duration_since(start))
                // A sleeping computer should not fill the file with hours of duplicate frames.
                .min(Duration::from_secs(3))
    }

    fn pause(&mut self, now: Instant) {
        self.accumulated = self.elapsed(now);
        self.since = None;
    }
}

struct Session {
    #[cfg(windows)]
    curtain: Option<curtain::Curtain>,
    #[cfg(windows)]
    hints: ScrollHints,
    #[cfg(windows)]
    escape: Option<escape::Escape>,
    mode: Mode,
    area: Rect,
    clock: Clock,
    scroll: Scroll,
    feed: Option<feed::Feed>,
    recording: Recording,
    ink: Option<ink::Overlay>,
    limited: bool,
}

impl Session {
    fn sample_scroll(&mut self, window: &WebviewWindow, now: Instant) -> Result<bool, String> {
        if self.scroll.height() != 0 && self.clock.since.is_none() {
            return Ok(false);
        }
        if self.feed.is_none() {
            self.feed = Some(feed::Feed::new(self.area)?);
        }
        let frames = self.feed.as_mut().unwrap().pull(window)?;
        self.clock.accumulated = self.clock.elapsed(now);
        self.clock.since = Some(now);
        let mut changed = false;
        for frame in frames {
            changed |= self.scroll.push(frame);
            if self.scroll.full {
                self.clock.pause(now);
                self.stop_feed(false)?;
                break;
            }
        }
        Ok(changed)
    }

    fn stop_feed(&mut self, drain: bool) -> Result<bool, String> {
        let Some(feed) = self.feed.take() else {
            return Ok(false);
        };
        let mut changed = false;
        for frame in feed.stop() {
            if !drain || self.scroll.full {
                break;
            }
            changed |= self.scroll.push(frame?);
        }
        Ok(changed)
    }

    fn step(&mut self, action: Action, window: &WebviewWindow) -> Result<Status, String> {
        // Keep the guard local until success: every early error tears down the UI.
        #[cfg(windows)]
        let mut curtain = curtain::for_step(self, &action, window)?;
        let mut changed = false;
        let now = Instant::now();
        let scroll = self.mode == Mode::Scroll;
        let mut fps = None;
        let mut frame_ms = None;
        if let Recording::Running(worker) = &self.recording {
            if action == Action::Undo {
                return Err("inactive".into());
            }
            let progress = worker.step(action, window)?;
            self.clock.accumulated = progress.elapsed;
            fps = progress.fps;
            frame_ms = progress.frame_ms;
            self.clock.since = (!progress.paused).then_some(now);
            self.limited = progress.limited;
            if progress.paused || progress.file.is_some() {
                self.ink.take();
            }
            if let Some(file) = progress.file {
                self.recording = Recording::Ready(file);
            }
        } else if scroll {
            // A cancelled export can restore either a running scroll or a
            // deliberately paused one. Both need the temporary key again.
            #[cfg(windows)]
            if self.escape.is_none() && matches!(action, Action::Pause | Action::Resume) {
                self.escape = escape::Escape::listen(window);
            }
            match action {
                Action::Pause => {
                    self.clock.pause(now);
                    changed = self.stop_feed(true)?;
                }
                Action::Resume if !self.scroll.full => {
                    self.clock.since.get_or_insert(now);
                }
                Action::Undo => {
                    // Do not add the discarded viewport again on the next timer tick.
                    self.clock.pause(now);
                    self.stop_feed(false)?;
                    changed = self.scroll.undo();
                }
                Action::Stop => {
                    // A quick wheel gesture followed by Finish may land between
                    // ticks. Don't omit the last band, or redo a paused undo.
                    if self.clock.since.is_some() {
                        changed = self.stop_feed(true)?;
                        if !self.scroll.full {
                            changed |= self.scroll.push(feed::read(window, self.area, false)?);
                        }
                    }
                    self.clock.pause(now);
                    #[cfg(windows)]
                    self.escape.take();
                }
                Action::Sample => changed = self.sample_scroll(window, now)?,
                _ => return Err("inactive".into()),
            }
        }
        let status = Status {
            elapsed: self.clock.elapsed(now).as_millis() as u64,
            fps,
            frame_ms,
            paused: self.clock.since.is_none(),
            finished: matches!(self.recording, Recording::Ready(_)),
            limited: self.limited || self.scroll.full,
            height: self.scroll.height(),
            viewport_top: self.scroll.viewport_top,
            can_undo: self.scroll.can_undo(),
            missed: self.scroll.missed,
            #[cfg(not(windows))]
            preview: changed.then(|| self.scroll.preview()).transpose()?,
            #[cfg(windows)]
            preview: None,
        };
        #[cfg(windows)]
        {
            if scroll {
                curtain.refresh(self, &status, changed)?;
            }
            curtain.finish(&mut self.curtain, status.finished);
        }
        Ok(status)
    }
}

// Cancellation must not have to wait behind the same lock as a driver call.
struct Live(Mutex<Session>, CancellationToken);
impl tauri::Resource for Live {}

fn session(window: &WebviewWindow, id: u32) -> Result<Arc<Live>, String> {
    require_editor(window)?;
    window.resources_table().get::<Live>(id).map_err(err)
}

#[tauri::command]
pub(crate) async fn live_probe(
    window: WebviewWindow,
    area: Rect,
    recording: Plan,
) -> Result<(), String> {
    require_editor(&window)?;
    let config = recording.validate(Mode::Video, area)?;
    if config.format != Format::Mp4 {
        return Err("parameters".into());
    }
    // Concurrent probes would compete for hardware sessions and temporarily
    // double the memory cost of large displays. Never probe on the GUI thread.
    static GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = GATE.lock().await;
    spawn_blocking(move || {
        if !bar::contains(layout()?.bounds, area) {
            return Err("area".into());
        }
        std::thread::Builder::new()
            .name("capture-mp4-probe".into())
            .spawn(move || mp4::probe(&config))
            .map_err(err)?
            .join()
            .map_err(|_| "encoder")?
            .map_err(|_| "encoder".to_owned())
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub(crate) async fn live_start(
    window: WebviewWindow,
    mode: Mode,
    area: Rect,
    recording: Option<Plan>,
    hints: Option<ScrollHints>,
) -> Result<u32, String> {
    require_editor(&window)?;
    #[cfg(not(windows))]
    let _ = hints;
    spawn_blocking(move || {
        let config = match (mode, recording) {
            (Mode::Scroll, None) => None,
            (Mode::Gif | Mode::Video, Some(plan)) => Some(plan.validate(mode, area)?),
            _ => return Err("parameters".into()),
        };
        if let Err(error) = bar::show(&window, area, mode) {
            bar::release(&window);
            return Err(error);
        }
        let valid = check_size(area.width, area.height).is_ok()
            && (mode != Mode::Scroll || (area.height >= 48 && area.width >= 32));
        let desktop = valid.then(layout).and_then(Result::ok);
        let Some(_desktop) = desktop.filter(|d| bar::contains(d.bounds, area)) else {
            bar::release(&window);
            return Err("area".into());
        };
        #[cfg(windows)]
        let curtain =
            curtain::Curtain::show(&window, area, &_desktop.monitors, mode == Mode::Scroll)
                .inspect_err(|_| bar::release(&window))?;
        let abort = CancellationToken::new();
        let recording = match config {
            Some(config) => Recording::Running(
                recorder::Worker::new(area, config, abort.clone())
                    .inspect_err(|_| bar::release(&window))?,
            ),
            None => Recording::Empty,
        };
        let live = Live(
            Mutex::new(Session {
                #[cfg(windows)]
                curtain: Some(curtain),
                #[cfg(windows)]
                hints: hints.unwrap_or_default(),
                #[cfg(windows)]
                escape: if mode == Mode::Scroll {
                    escape::Escape::listen(&window)
                } else {
                    None
                },
                mode,
                area,
                clock: Clock::default(),
                scroll: Scroll::default(),
                feed: None,
                recording,
                ink: None,
                limited: false,
            }),
            abort,
        );
        Ok(window.resources_table().add(live))
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub(crate) async fn live_step(
    window: WebviewWindow,
    id: u32,
    action: Action,
) -> Result<Status, String> {
    let live = session(&window, id)?;
    spawn_blocking(move || {
        let mut session = live.0.lock().map_err(err)?;
        let result = session.step(action, &window);
        if result.is_err() {
            session.ink.take();
            if session.mode != Mode::Scroll {
                session.clock.pause(Instant::now());
            }
            session.stop_feed(false)?;
        }
        result
    })
    .await
    .map_err(err)?
}

#[tauri::command]
pub(crate) async fn live_image(window: WebviewWindow, id: u32) -> Result<Response, String> {
    let live = session(&window, id)?;
    spawn_blocking(move || live.0.lock().map_err(err)?.scroll.png().map(Response::new))
        .await
        .map_err(err)?
}

#[tauri::command]
pub(crate) async fn live_save(window: WebviewWindow, id: u32) -> Result<bool, String> {
    let live = session(&window, id)?;
    let ext = {
        let session = live.0.lock().map_err(err)?;
        let Recording::Ready(clip) = &session.recording else {
            return Err("inactive".into());
        };
        clip.format.extension()
    };
    window.set_focusable(true).map_err(err)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let file = rfd::AsyncFileDialog::new()
        .set_parent(&window)
        .set_file_name(format!("iPaste-{stamp}.{ext}"))
        .add_filter(ext.to_uppercase(), &[ext])
        .save_file()
        .await;
    let Some(file) = file else {
        return Ok(false);
    };
    spawn_blocking(move || {
        let mut session = live.0.lock().map_err(err)?;
        let Recording::Ready(clip) = &mut session.recording else {
            return Err("inactive".into());
        };
        clip.save(file.path())
    })
    .await
    .map_err(err)??;
    Ok(true)
}

#[tauri::command]
pub(crate) async fn live_cancel(window: WebviewWindow, id: u32) -> Result<(), String> {
    require_editor(&window)?;
    let live = window.resources_table().take::<Live>(id).map_err(err)?;
    live.1.cancel();
    let stopped = spawn_blocking(move || {
        let mut state = live.0.lock().map_err(err)?;
        state.ink.take();
        state.recording = Recording::Empty;
        state.stop_feed(false)
    })
    .await
    .map_err(err);
    bar::release(&window);
    stopped??;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_does_not_extend_the_recording() {
        let t = Instant::now();
        let mut clock = Clock {
            since: Some(t),
            ..Clock::default()
        };
        clock.pause(t + Duration::from_millis(125));
        clock.pause(t + Duration::from_secs(8));
        clock.since = Some(t + Duration::from_secs(10));
        assert_eq!(
            clock.elapsed(t + Duration::from_secs(11)),
            Duration::from_millis(1125)
        );
    }
}
