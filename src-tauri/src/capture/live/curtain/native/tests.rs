//! Opt-in compositor regression. Use only this test's own white target and
//! dark control bar. No full-desktop captures or saved images.
use super::*;
use crate::capture::{
    desktop::{capture, Rect},
    live::curtain::geometry::plan,
};
use windows_sys::Win32::{
    Graphics::{Dwm::DwmFlush, Gdi::UpdateWindow},
    System::{
        LibraryLoader::GetModuleHandleW,
        SystemServices::{SS_BLACKRECT, SS_WHITERECT},
    },
    UI::WindowsAndMessaging::{SetWindowPos, WS_VISIBLE},
};

struct Popup(HWND);

impl Popup {
    fn new(r: Rect, fill: u32) -> Self {
        // SAFETY: stock STATIC class; all windows are owned by this test thread.
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                windows_sys::w!("STATIC"),
                null(),
                WS_POPUP | WS_VISIBLE | fill,
                r.x,
                r.y,
                r.width as i32,
                r.height as i32,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            assert!(!hwnd.is_null());
            UpdateWindow(hwnd);
            Self(hwnd)
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.0) };
    }
}

#[test]
#[ignore = "requires an unlocked Windows desktop with DWM"]
fn live_guides_and_controls_clear_a_topmost_target() {
    let _dpi = DpiScope::enter().unwrap();
    let target = Rect {
        x: 128,
        y: 128,
        width: 240,
        height: 160,
    };
    let area = Rect {
        x: 160,
        y: 168,
        width: 176,
        height: 88,
    };
    let controls = Rect {
        x: 136,
        y: 136,
        width: 64,
        height: 18,
    };
    let bar = Popup::new(controls, SS_BLACKRECT);
    // Stock STATIC colors follow the system theme, not literal black/white.
    unsafe { DwmFlush() };
    let bar_color = capture(controls, false).unwrap().get_pixel(12, 8).0;
    let page = Popup::new(target, SS_WHITERECT);
    // Reproduce the ordering after hiding the focused editor: the topmost
    // page is ahead of the topmost bar, despite both having WS_EX_TOPMOST.
    unsafe {
        assert_ne!(
            SetWindowPos(
                page.0,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE
            ),
            0
        );
        DwmFlush();
    }
    let page_color = capture(controls, false).unwrap().get_pixel(12, 8).0;
    assert_ne!(page_color, bar_color, "target did not cover the controls");
    let panes = plan(area, &[target], &[1.0]).unwrap();
    let mut windows = Windows::default();
    let frame = windows.show(bar.0 as usize, &panes).and_then(|()| {
        unsafe { DwmFlush() };
        capture(target, false)
    });
    windows.destroy();
    let frame = frame.unwrap();
    let pixel = |x, y| frame.get_pixel(x, y).0;
    assert_eq!(pixel(20, 16), bar_color, "controls under the curtain");
    assert_ne!(pixel(10, 80), page_color, "missing outer shade");
    for (x, y) in [(31, 80), (208, 80), (120, 39), (120, 128)] {
        assert_eq!(pixel(x, y), [65, 145, 255, 255], "hidden border at {x},{y}");
    }
    for (x, y) in [(32, 40), (207, 40), (32, 127), (207, 127)] {
        assert_eq!(pixel(x, y), page_color, "guide entered the capture hole");
    }
}
