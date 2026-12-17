use crate::documents::err;
use std::io;
use windows_sys::Win32::{
    Foundation::{GetLastError, SetLastError, HWND},
    UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, SetWindowPos, ShowWindow, GWL_EXSTYLE, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOWNA, WS_EX_APPWINDOW,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    },
};

pub(super) fn set_tool_window(window: &tauri::WebviewWindow, docked: bool) -> Result<(), String> {
    let hwnd = window.hwnd().map_err(err)?.0;
    // SAFETY: use the editor's HWND only for this synchronous UI-thread command.
    unsafe { update_style(hwnd, docked) }.map_err(err)?;
    // Keep Tao's taskbar state in sync, including after Explorer restarts.
    window.set_skip_taskbar(docked).map_err(err)?;
    if !docked {
        window.set_focus().map_err(err)?;
    }
    Ok(())
}

unsafe fn update_style(hwnd: HWND, docked: bool) -> io::Result<()> {
    SetLastError(0);
    let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if style == 0 && GetLastError() != 0 {
        return Err(io::Error::last_os_error());
    }
    let tool = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let next = if docked {
        (style & !WS_EX_APPWINDOW) | tool
    } else {
        (style & !tool) | WS_EX_APPWINDOW
    };
    if style == next {
        return Ok(());
    }

    // The shell re-evaluates taskbar eligibility when a hidden window is shown.
    // Always restore visibility, even if changing the style fails.
    let visible = ShowWindow(hwnd, SW_HIDE) != 0;
    let result = apply_style(hwnd, next);
    if visible {
        ShowWindow(hwnd, SW_SHOWNA);
    }
    result
}

unsafe fn apply_style(hwnd: HWND, next: u32) -> io::Result<()> {
    SetLastError(0);
    let previous = SetWindowLongW(hwnd, GWL_EXSTYLE, next as i32);
    if previous == 0 && GetLastError() != 0 {
        return Err(io::Error::last_os_error());
    }
    if SetWindowPos(
        hwnd,
        std::ptr::null_mut(),
        0,
        0,
        0,
        0,
        SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
    ) == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[test]
fn docking_round_trips_native_window_styles_without_revealing_a_hidden_editor() {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, IsWindowVisible, WS_EX_ACCEPTFILES, WS_POPUP,
    };

    // Use a hidden, thread-local Win32 window without starting Tauri or WebView2.
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW | WS_EX_ACCEPTFILES,
            windows_sys::w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            44,
            52,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!hwnd.is_null(), "{}", io::Error::last_os_error());
        let original = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        for docked in [true, true, false, true, false] {
            update_style(hwnd, docked).unwrap();
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            assert_eq!(style & WS_EX_TOOLWINDOW != 0, docked);
            assert_eq!(style & WS_EX_NOACTIVATE != 0, docked);
            assert_eq!(style & WS_EX_APPWINDOW != 0, !docked);
            assert_ne!(style & WS_EX_ACCEPTFILES, 0);
            assert_eq!(IsWindowVisible(hwnd), 0);
            if !docked {
                assert_eq!(style, original);
            }
        }
        DestroyWindow(hwnd);
    }
}
