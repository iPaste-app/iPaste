//! A live session owns click-through Win32 surfaces. The Tauri
//! event loop already pumps their messages; no polling or capture-thread UI.
mod geometry;
mod native;
mod scroll_hud;
#[cfg(test)]
mod tests;

use super::{bar, err, layout, Action, Mode, Recording, Rect, Session, Status};
use crate::capture::desktop::monitor_scales;
use std::sync::mpsc;
use tauri::{AppHandle, Manager, WebviewWindow};

pub(super) struct Curtain {
    // Don't retain the WebviewWindow that owns the session's resource table.
    app: AppHandle,
    windows: native::Windows,
    hud: Option<scroll_hud::Hud>,
}

impl Curtain {
    pub(super) fn show(
        window: &WebviewWindow,
        area: Rect,
        monitors: &[Rect],
        scroll: bool,
    ) -> Result<Self, String> {
        let scales = monitor_scales(monitors)?;
        let panes = geometry::panes(area, monitors, &scales, scroll)?;
        let slots = if scroll {
            let pos = window.outer_position().map_err(err)?;
            let size = window.outer_size().map_err(err)?;
            let bar = Rect {
                x: pos.x,
                y: pos.y,
                width: size.width,
                height: size.height,
            };
            Some(scroll_hud::Layout::new(area, bar, monitors, &scales))
        } else {
            None
        };
        let mut curtain = Self {
            app: window.app_handle().clone(),
            windows: native::Windows::default(),
            hud: None,
        };
        if panes.is_empty() {
            return Ok(curtain);
        }
        let bar = window.hwnd().map_err(err)?.0 as usize;
        let (tx, rx) = mpsc::sync_channel(1);
        window
            .run_on_main_thread(move || {
                let result = curtain.windows.show(bar, &panes).and_then(|()| {
                    if let Some(layout) = slots {
                        curtain.hud =
                            Some(scroll_hud::Hud::new(&mut curtain.windows, bar, layout)?);
                    }
                    Ok(curtain)
                });
                // A partial setup or a lost receiver also drops the guard here.
                let _ = tx.send(result);
            })
            .map_err(err)?;
        rx.recv().map_err(err)?
    }
}

impl Drop for Curtain {
    fn drop(&mut self) {
        if !self.windows.is_empty() {
            // DestroyWindow is thread-affine. Never wait here: the main thread
            // may itself be clearing the resource table during shutdown.
            let windows = std::mem::take(&mut self.windows);
            let _ = self.app.run_on_main_thread(move || windows.destroy());
        }
    }
}

pub(super) fn for_step(
    session: &mut Session,
    action: &Action,
    window: &WebviewWindow,
) -> Result<Step<Curtain>, String> {
    let ready = matches!(session.recording, Recording::Ready(_));
    // Finishing a scroll freezes a retryable image. Keep the guide through a
    // cancelled save dialog; release it together with the native image instead.
    let scroll = session.mode == Mode::Scroll;
    let transition = if scroll && *action == Action::Stop {
        &Action::Pause
    } else {
        action
    };
    Step::begin(&mut session.curtain, transition, ready, || {
        let desktop = layout()?;
        if !bar::contains(desktop.bounds, session.area) {
            return Err("display".into());
        }
        Curtain::show(window, session.area, &desktop.monitors, scroll)
    })
}

// Stop can itself sample a final viewport. Keep ownership until that sample is
// done, but never restore the guard on an error, unwind or completed recording.
pub(super) struct Step<T> {
    guard: Option<T>,
    stopping: bool,
}

impl Step<Curtain> {
    pub(super) fn refresh(
        &mut self,
        session: &Session,
        status: &Status,
        changed: bool,
    ) -> Result<(), String> {
        let Some(guard) = &mut self.guard else {
            return Ok(());
        };
        let Some(hud) = &mut guard.hud else {
            return Ok(());
        };
        let Some(paint) = hud.update(
            &session.scroll,
            session.area,
            status,
            &session.hints,
            changed,
        ) else {
            return Ok(());
        };
        // No work on stationary ticks. Wait for this UI commit before the
        // session can drop its HWNDs or request another frame.
        let (tx, rx) = mpsc::sync_channel(1);
        guard
            .app
            .run_on_main_thread(move || {
                let _ = tx.send(paint.show());
            })
            .map_err(err)?;
        rx.recv().map_err(err)?
    }
}

impl<T> Step<T> {
    fn begin(
        slot: &mut Option<T>,
        action: &Action,
        ready: bool,
        retry: impl FnOnce() -> Result<T, String>,
    ) -> Result<Self, String> {
        let stopping = ready || *action == Action::Stop;
        let mut guard = slot.take();
        // Only a retry after an error needs fresh display geometry. An ordinary
        // pause, undo, resume or sample neither redraws nor queries the desktop.
        if guard.is_none() && !stopping && matches!(action, Action::Resume | Action::Sample) {
            guard = Some(retry()?);
        }
        Ok(Self { guard, stopping })
    }

    pub(super) fn finish(self, slot: &mut Option<T>, finished: bool) {
        if !self.stopping && !finished {
            *slot = self.guard;
        }
    }
}
