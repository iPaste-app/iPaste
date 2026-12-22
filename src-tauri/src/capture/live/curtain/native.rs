mod layer;
pub(super) use layer::Layer;
#[cfg(test)]
mod tests;

use super::geometry::{Bounds, Tone};
use std::{
    io,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::PCWSTR,
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED,
                DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
            },
            Gdi::{
                BeginPaint, EndPaint, FillRect, GetStockObject, RedrawWindow, SetDCBrushColor,
                DC_BRUSH, PAINTSTRUCT, RDW_INVALIDATE, RDW_UPDATENOW,
            },
        },
        UI::{
            HiDpi::{
                SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE,
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            },
            WindowsAndMessaging::{
                BeginDeferWindowPos, CreateWindowExW, DefWindowProcW, DeferWindowPos,
                DestroyWindow, EndDeferWindowPos, GetClassInfoW, GetWindowLongPtrW, GetWindowLongW,
                GetWindowRect, IsWindowVisible, RegisterClassW, SetLayeredWindowAttributes,
                SetWindowLongPtrW, GWLP_HINSTANCE, GWLP_USERDATA, GWL_EXSTYLE, HTTRANSPARENT,
                HWND_TOPMOST, LWA_ALPHA, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE,
                SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_SHOWWINDOW, WINDOWPOS, WM_CLOSE, WM_DPICHANGED,
                WM_ERASEBKGND, WM_MOUSEACTIVATE, WM_NCHITTEST, WM_PAINT, WM_WINDOWPOSCHANGING,
                WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
};

const CLASS: PCWSTR = windows_sys::w!("iPaste.Live.Curtain");
// WS_EX_TRANSPARENT on a layered window passes input through even to a window
// on another thread; HTTRANSPARENT by itself would only cover our own thread.
const STYLE: u32 =
    WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;

fn last_error(api: &str) -> String {
    format!("{api}: {}", io::Error::last_os_error())
}

struct DpiScope(DPI_AWARENESS_CONTEXT);

impl DpiScope {
    fn enter() -> Result<Self, String> {
        for mode in [
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE,
        ] {
            let previous = unsafe { SetThreadDpiAwarenessContext(mode) };
            if !previous.is_null() {
                return Ok(Self(previous));
            }
        }
        Err(last_error("SetThreadDpiAwarenessContext"))
    }
}

impl Drop for DpiScope {
    fn drop(&mut self) {
        unsafe { SetThreadDpiAwarenessContext(self.0) };
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // USERDATA holds only a nonzero COLORREF, never a borrowed Rust pointer.
    // SAFETY: User32 supplies the message-specific parameters on our UI thread.
    unsafe {
        match msg {
            WM_NCHITTEST => HTTRANSPARENT as LRESULT,
            WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
            WM_CLOSE | WM_DPICHANGED => 0, // Only the guard can close or replace a pane.
            WM_WINDOWPOSCHANGING if l != 0 && GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0 => {
                // Once measured, never accept an automatic resize or relocation
                // (e.g. on a work-area change) into the physical capture hole.
                (*(l as *mut WINDOWPOS)).flags |= SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT if GetWindowLongPtrW(hwnd, GWLP_USERDATA) != 0 => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                SetDCBrushColor(dc, GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32);
                FillRect(dc, &ps.rcPaint, GetStockObject(DC_BRUSH));
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcW(hwnd, msg, w, l),
        }
    }
}

fn register(bar: HWND) -> Result<HINSTANCE, String> {
    // One process-local class; no per-session brushes or class registrations.
    unsafe {
        let instance = GetWindowLongPtrW(bar, GWLP_HINSTANCE) as HINSTANCE;
        if instance.is_null() || GetWindowLongW(bar, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST == 0 {
            return Err("display".into());
        }
        if GetClassInfoW(instance, CLASS, &mut WNDCLASSW::default()) == 0 {
            let class = WNDCLASSW {
                hInstance: instance,
                lpszClassName: CLASS,
                lpfnWndProc: Some(procedure),
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(last_error("RegisterClassW"));
            }
        }
        Ok(instance)
    }
}

// Opaque identities may travel with the session; every User32 operation,
// including rollback of a partially built set, runs on the same UI thread.
#[derive(Default)]
pub(super) struct Windows(Vec<usize>);

impl Windows {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn destroy(self) {
        for id in self.0 {
            unsafe { DestroyWindow(id as HWND) };
        }
    }

    pub(super) fn show(&mut self, bar: usize, panes: &[(Bounds, Tone)]) -> Result<(), String> {
        let _dpi = DpiScope::enter()?;
        let bar = bar as HWND;
        let instance = register(bar)?;
        for &(bounds, tone) in panes {
            self.create(instance, bounds, tone)?;
        }

        // Hiding the editor to hand focus back can leave its HWND below other
        // topmost windows. Raise the panes independently, then the controls last
        // in the same batch, without taking focus from the scrolling target.
        let flags = SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE;
        unsafe {
            let mut batch = BeginDeferWindowPos(self.0.len() as i32 + 1);
            if batch.is_null() {
                return Err(last_error("BeginDeferWindowPos"));
            }
            for hwnd in self.0.iter().map(|&id| id as HWND).chain([bar]) {
                batch = DeferWindowPos(batch, hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
                if batch.is_null() {
                    return Err(last_error("DeferWindowPos"));
                }
            }
            if EndDeferWindowPos(batch) == 0 {
                return Err(last_error("EndDeferWindowPos"));
            }
            // A shown layered window is not necessarily painted. Flush its first
            // fill on the UI thread before live_start can allow the first frame.
            for &id in &self.0 {
                let hwnd = id as HWND;
                if IsWindowVisible(hwnd) == 0 {
                    return Err("Capture boundary is hidden".into());
                }
                if RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_UPDATENOW) == 0 {
                    return Err(last_error("RedrawWindow"));
                }
            }
        }
        Ok(())
    }

    fn create(&mut self, instance: HINSTANCE, r: Bounds, tone: Tone) -> Result<(), String> {
        // COLORREF is BGR. Match the editor's #091326 veil and #4191ff line,
        // separated by a one-device-pixel ink edge for contrast on light scenes.
        let (color, alpha) = match tone {
            Tone::Shade => (0x261309, 92),
            Tone::ScrollShade => (0x080503, 138),
            Tone::Keyline => (0x381d0b, 156),
            Tone::Blue => (0xff9141, 255),
        };
        // SAFETY: the class and instance are registered above. No parent,
        // callback data, or desktop DC is borrowed beyond any of these calls.
        unsafe {
            let hwnd = CreateWindowExW(
                STYLE,
                CLASS,
                null(),
                WS_POPUP,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(last_error("CreateWindowExW"));
            }
            self.0.push(hwnd as usize);
            let mut actual = RECT::default();
            if GetWindowRect(hwnd, &mut actual) == 0
                || (actual.left, actual.top, actual.right, actual.bottom)
                    != (r.left, r.top, r.right, r.bottom)
            {
                return Err("display".into());
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, color);
            if GetWindowLongPtrW(hwnd, GWLP_USERDATA) != color {
                return Err(last_error("SetWindowLongPtrW"));
            }
            if SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA) == 0 {
                return Err(last_error("SetLayeredWindowAttributes"));
            }
            // The panes end strictly OUTSIDE the captured pixels. Only the
            // draggable control bar needs capture exclusion. Applying it here
            // also removes the selection guides from mirrored desktops.
            for (attribute, value) in [
                (DWMWA_TRANSITIONS_FORCEDISABLED, 1),
                (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND),
            ] {
                DwmSetWindowAttribute(
                    hwnd,
                    attribute as u32,
                    (&raw const value).cast(),
                    size_of::<i32>() as u32,
                );
            }
        }
        Ok(())
    }
}
