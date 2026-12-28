//! Keep the actual desktop-sized HWND clipped until the current renderer has
//! painted. Never make transparency or a DOM `pointer-events` rule responsible
//! for protecting the desktop from an unresponsive WebView.
use super::FrameInfo;
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{
        CreateRectRgn, DeleteObject, GetWindowRgnBox, SetWindowRgn, NULLREGION, SIMPLEREGION,
    },
};

#[derive(Clone, Copy)]
pub(super) struct Clip(Option<(i32, i32)>);

impl Clip {
    pub(super) const EMPTY: Self = Self(None);

    // A wholly clipped window can remain occluded to the compositor. Leave
    // exactly ONE physical pixel on a real display, away from the pointer.
    // The top-left of the virtual desktop can be in a gap between monitors.
    pub(super) fn preview(info: &FrameInfo) -> Result<Self, String> {
        let (cx, cy) = info.cursor;
        let point = info
            .monitors
            .iter()
            .flat_map(|m| {
                let right = m.x.saturating_add_unsigned(m.width.saturating_sub(1));
                let bottom = m.y.saturating_add_unsigned(m.height.saturating_sub(1));
                [(m.x, m.y), (right, bottom)]
            })
            .max_by_key(|&(x, y)| u64::from(x.abs_diff(cx)) + u64::from(y.abs_diff(cy)))
            .ok_or("Missing preview display")?;
        let x = point
            .0
            .checked_sub(info.bounds.x)
            .ok_or("Invalid preview x")?;
        let y = point
            .1
            .checked_sub(info.bounds.y)
            .ok_or("Invalid preview y")?;
        if x < 0 || x as u32 >= info.bounds.width || y < 0 || y as u32 >= info.bounds.height {
            return Err("Preview outside capture bounds".into());
        }
        Ok(Self(Some((x, y))))
    }

    pub(super) fn matches(self, hwnd: HWND) -> bool {
        let mut rect = RECT::default();
        let kind = unsafe { GetWindowRgnBox(hwnd, &mut rect) };
        match self.0 {
            None => kind == NULLREGION,
            Some((x, y)) => {
                kind == SIMPLEREGION
                    && (rect.left, rect.top, rect.right, rect.bottom) == (x, y, x + 1, y + 1)
            }
        }
    }

    pub(super) fn apply(self, hwnd: HWND) -> Result<(), String> {
        let (x, y) = self.0.unwrap_or_default();
        let edge = i32::from(self.0.is_some());
        // SAFETY: Windows owns the region only after a successful SetWindowRgn.
        unsafe {
            let region = CreateRectRgn(x, y, x + edge, y + edge);
            if region.is_null() {
                return Err("Cannot allocate capture region".into());
            }
            if SetWindowRgn(hwnd, region, 0) == 0 {
                DeleteObject(region);
                return Err("Cannot protect capture window".into());
            }
        }
        if !self.matches(hwnd) {
            return Err("Capture clip could not be verified".into());
        }
        Ok(())
    }
}
