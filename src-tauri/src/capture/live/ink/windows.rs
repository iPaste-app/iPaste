//! Both windows are topmost, but clicking the webview must never cover the
//! draggable controls. Keep their order independent of the bar's coordinates.
use crate::capture::{
    desktop::{position_overlay, Rect},
    err,
};
use tauri::WebviewWindow;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND,
    },
    UI::WindowsAndMessaging::{
        GetWindow, GetWindowLongW, IsIconic, IsWindowVisible, SetWindowPos, GWL_EXSTYLE,
        GW_HWNDPREV, HWND_TOPMOST, MA_NOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
        SWP_NOSIZE, SWP_NOZORDER, WINDOWPOS, WM_MOUSEACTIVATE, WM_NCDESTROY, WM_WINDOWPOSCHANGING,
        WS_EX_TOPMOST,
    },
};

// The three common-controls helpers are gated behind Win32_UI_Shell in
// windows-sys. Use the subclass chain, not a replacement for Tao's WNDPROC.
type Subclass = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: HWND, proc: Subclass, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(hwnd: HWND, proc: Subclass, id: usize) -> i32;
    fn DefSubclassProc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT;
}

const KEEP_RECT: u32 = SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE;

unsafe extern "system" fn keep_below(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: User32 supplies a writable WINDOWPOS for this message. We only
    // pin the measured geometry and order; the WebView still gets the click.
    unsafe {
        match msg {
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
            WM_WINDOWPOSCHANGING if l != 0 => {
                (*(l as *mut WINDOWPOS)).flags |= KEEP_RECT | SWP_NOZORDER;
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, keep_below, id);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

pub(super) fn show(ink: &WebviewWindow, bar: &WebviewWindow, area: Rect) -> Result<(), String> {
    let hwnd = ink.hwnd().map_err(err)?.0;
    let controls = bar.hwnd().map_err(err)?.0;
    position_overlay(hwnd, area)?;
    // SAFETY: Both HWNDs are borrowed on their owning UI thread. Order the
    // hidden window first, then prevent ShowWindow or a later mouse activation
    // from raising it. The subclass retains no handles or Rust pointers.
    unsafe {
        if IsWindowVisible(controls) == 0 || IsIconic(controls) != 0 {
            return Err("inactive".into());
        }
        // Older DWM versions may ignore the corner preference. Don't animate
        // a full-screen surface into the recording or crop the corner pixels.
        for (attribute, value) in [
            (DWMWA_TRANSITIONS_FORCEDISABLED, 1),
            (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND),
        ] {
            DwmSetWindowAttribute(
                hwnd,
                attribute as u32,
                (&raw const value).cast(),
                std::mem::size_of::<i32>() as u32,
            );
        }
        if SetWindowPos(controls, HWND_TOPMOST, 0, 0, 0, 0, KEEP_RECT) == 0
            || SetWindowPos(hwnd, controls, 0, 0, 0, 0, KEEP_RECT) == 0
        {
            return Err(err(std::io::Error::last_os_error()));
        }
        if SetWindowSubclass(hwnd, keep_below, 1, 0) == 0 {
            return Err("Cannot protect the recording controls".into());
        }
        ink.show().map_err(err)?;
        if IsWindowVisible(hwnd) == 0
            || GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST == 0
            || GetWindow(hwnd, GW_HWNDPREV) != controls
        {
            return Err("Cannot place ink below the recording controls".into());
        }
    }
    Ok(())
}
