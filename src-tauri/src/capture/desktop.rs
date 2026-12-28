//! Desktop coordinates are signed, top-left based and independent of the capture origin.
//! Windows and X11 use device pixels. macOS uses the primary display's backing scale
//! for the entire desktop, matching tao's global cursor coordinates.
use image::RgbaImage;
use serde::{Deserialize, Serialize};

#[cfg(windows)]
#[path = "desktop/windows.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "desktop/x11.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "desktop/macos.rs"]
mod platform;

#[cfg(target_os = "macos")]
pub(crate) use platform::coordinate_scale;
#[cfg(windows)]
pub(crate) use platform::{
    capture_still, configure_overlay, monitor_scales, position_overlay, screen_layout, VideoSource,
    WindowRegions,
};

#[cfg(not(windows))]
pub(crate) struct VideoSource {
    area: Rect,
    cursor: bool,
}

#[cfg(not(windows))]
impl VideoSource {
    pub(crate) fn open(area: Rect, cursor: bool) -> Result<Self, String> {
        area.validate()?;
        Ok(Self { area, cursor })
    }

    pub(crate) fn read(&mut self, _spare: Option<RgbaImage>) -> Result<RgbaImage, String> {
        platform::capture(self.area, self.cursor)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct Desktop {
    pub bounds: Rect,
    pub monitors: Vec<Rect>,
    /// Visible top-level window frames, front to back, clipped to the desktop.
    pub windows: Vec<Rect>,
    pub cursor: (i32, i32),
}

impl Rect {
    fn from_edges(x: i32, y: i32, right: i32, bottom: i32) -> Option<Self> {
        (right > x && bottom > y).then(|| Self {
            x,
            y,
            width: right.abs_diff(x),
            height: bottom.abs_diff(y),
        })
    }

    fn right(self) -> i32 {
        self.x.saturating_add_unsigned(self.width)
    }

    fn bottom(self) -> i32 {
        self.y.saturating_add_unsigned(self.height)
    }

    fn intersection(self, other: Self) -> Option<Self> {
        Self::from_edges(
            self.x.max(other.x),
            self.y.max(other.y),
            self.right().min(other.right()),
            self.bottom().min(other.bottom()),
        )
    }

    fn validate(self) -> Result<(), String> {
        // Reject malformed IPC input before any allocation or narrowing for native APIs.
        const MAX_PIXELS: u64 = 128 * 1024 * 1024;
        if self.width == 0
            || self.height == 0
            || self.x.checked_add_unsigned(self.width).is_none()
            || self.y.checked_add_unsigned(self.height).is_none()
            || u64::from(self.width) * u64::from(self.height) > MAX_PIXELS
        {
            return Err("Invalid or oversized capture area".into());
        }
        Ok(())
    }
}

impl Desktop {
    fn from_parts(
        monitors: Vec<Rect>,
        windows: Vec<Rect>,
        cursor: (i32, i32),
    ) -> Result<Self, String> {
        let mut bounds = *monitors.first().ok_or("No active display")?;
        for screen in &monitors[1..] {
            bounds = Rect::from_edges(
                bounds.x.min(screen.x),
                bounds.y.min(screen.y),
                bounds.right().max(screen.right()),
                bounds.bottom().max(screen.bottom()),
            )
            .ok_or("Invalid display geometry")?;
        }
        let mut desktop = Self {
            bounds,
            monitors,
            windows: Vec::with_capacity(windows.len()),
            cursor,
        };
        for window in windows {
            desktop.add_window(window);
        }
        Ok(desktop)
    }

    fn add_window(&mut self, window: Rect) -> Option<usize> {
        let clipped = window.intersection(self.bounds)?;
        if !self
            .monitors
            .iter()
            .any(|screen| screen.intersection(clipped).is_some())
        {
            return None;
        }
        self.windows.push(clipped);
        Some(self.windows.len() - 1)
    }
}

pub(crate) fn layout() -> Result<Desktop, String> {
    platform::layout()
}

/// Called exclusively on the dedicated live workers, never a pool thread.
pub(super) fn live_frame(area: Rect, cursor: bool) -> Result<RgbaImage, String> {
    area.validate()?;
    #[cfg(windows)]
    {
        platform::live_frame(area, cursor)
    }
    #[cfg(not(windows))]
    {
        platform::capture(area, cursor)
    }
}

/// Read only this frame's requested region. Neither the window list nor the
/// cursor image from `layout` is reused when taking a delayed shot or recording.
pub(crate) fn capture(area: Rect, cursor: bool) -> Result<RgbaImage, String> {
    area.validate()?;
    platform::capture(area, cursor)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::*;
    const UNSUPPORTED: &str = "Desktop capture requires Windows, macOS, or Linux with X11";

    pub(super) fn layout() -> Result<Desktop, String> {
        Err(UNSUPPORTED.into())
    }

    pub(super) fn capture(_: Rect, _: bool) -> Result<RgbaImage, String> {
        Err(UNSUPPORTED.into())
    }
}

#[cfg(test)]
#[path = "desktop/tests.rs"]
mod tests;
