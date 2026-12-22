//! Resources with exactly the lifetime of an active recording segment.
use super::super::{bar, options::Config, Rect, WebviewWindow};
use crate::capture::desktop::VideoSource;
use image::RgbaImage;

pub(super) struct Source {
    desktop: VideoSource,
    area: Rect,
    window: WebviewWindow,
    #[cfg(windows)]
    hwnd: windows_sys::Win32::Foundation::HWND,
    #[cfg(windows)]
    _resolution: Resolution,
}

impl Source {
    pub(super) fn open(
        window: &WebviewWindow,
        area: Rect,
        config: &Config,
    ) -> Result<Self, String> {
        bar::check(window, area)?;
        Ok(Self {
            desktop: VideoSource::open(area, config.effects.mouse == "system")?,
            area,
            window: window.clone(),
            #[cfg(windows)]
            hwnd: window.hwnd().map_err(crate::capture::err)?.0,
            #[cfg(windows)]
            _resolution: Resolution::request(config.fps),
        })
    }

    pub(super) fn read(&mut self, spare: Option<RgbaImage>) -> Result<RgbaImage, String> {
        // Avoid two synchronous WebView/UI-thread round trips every frame. We
        // still verify exclusion on every grab, including while dragging.
        #[cfg(windows)]
        let protected = bar::protected(self.hwnd);
        #[cfg(not(windows))]
        let protected = false;
        if !protected {
            bar::check(&self.window, self.area)?;
        }
        let image = self.desktop.read(spare)?;
        if image.dimensions() != (self.area.width, self.area.height) {
            return Err("display".into());
        }
        Ok(image)
    }
}

// Bound the lifetime of the timer request. Paused recordings, previews,
// preflight, save dialogs and ordinary screenshots need no high-rate timer.
#[cfg(windows)]
struct Resolution(bool);

#[cfg(windows)]
impl Resolution {
    fn request(fps: u32) -> Self {
        Self(fps >= 24 && unsafe { windows::Win32::Media::timeBeginPeriod(1) } == 0)
    }
}

#[cfg(windows)]
impl Drop for Resolution {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows::Win32::Media::timeEndPeriod(1) };
        }
    }
}
