//! A frozen desktop is a physical surface, not an ordinary resizable app window.
//! Moving and sizing it separately can trigger two different monitor DPI changes.
use super::{last_error, DpiScope, Rect};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND,
    },
    Graphics::Gdi::{ClientToScreen, MonitorFromRect, MONITOR_DEFAULTTONULL},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            GetClientRect, GetWindowRect, SetWindowPos, SWP_NOACTIVATE, SWP_NOOWNERZORDER,
            SWP_NOZORDER,
        },
    },
};

pub(crate) fn configure_overlay(hwnd: HWND) {
    // No shell entrance/exit animation over a full-desktop transparent window.
    for (attr, value) in [
        (DWMWA_TRANSITIONS_FORCEDISABLED, 1),
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND),
    ] {
        // Best effort: older Windows builds don't support the corner preference.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attr as u32,
                (&raw const value).cast(),
                size_of::<i32>() as u32,
            )
        };
    }
}

// Per-display DPI only sizes the controls. Never scale BitBlt's coordinates or
// the frozen image by a monitor's DPI, including when the primary is on the right.
pub(crate) fn monitor_scales(monitors: &[Rect]) -> Result<Vec<f64>, String> {
    let _dpi = DpiScope::enter()?;
    Ok(monitors
        .iter()
        .map(|m| {
            let bounds = RECT {
                left: m.x,
                top: m.y,
                right: m.right(),
                bottom: m.bottom(),
            };
            let (mut x, mut y) = (0, 0);
            // SAFETY: the input rect and both output integers live across the call.
            let display = unsafe { MonitorFromRect(&bounds, MONITOR_DEFAULTTONULL) };
            if !display.is_null()
                && unsafe { GetDpiForMonitor(display, MDT_EFFECTIVE_DPI, &mut x, &mut y) } >= 0
            {
                f64::from(x) / 96.0
            } else {
                0.0 // Fall back to the WebView's DPI if this display was unplugged.
            }
        })
        .collect())
}

struct WindowBounds {
    outer: Rect,
    client: Rect,
}

fn measure(hwnd: HWND) -> Result<WindowBounds, String> {
    let mut outer = RECT::default();
    let mut client = RECT::default();
    let mut origin = POINT::default();
    // SAFETY: the editor owns the HWND; these output buffers are stack-owned.
    unsafe {
        if GetWindowRect(hwnd, &mut outer) == 0 {
            return Err(last_error("GetWindowRect"));
        }
        if GetClientRect(hwnd, &mut client) == 0 {
            return Err(last_error("GetClientRect"));
        }
        if ClientToScreen(hwnd, &mut origin) == 0 {
            return Err(last_error("ClientToScreen"));
        }
    }
    Ok(WindowBounds {
        outer: Rect {
            x: outer.left,
            y: outer.top,
            width: outer.right.abs_diff(outer.left),
            height: outer.bottom.abs_diff(outer.top),
        },
        client: Rect {
            x: origin.x,
            y: origin.y,
            width: client.right.abs_diff(client.left),
            height: client.bottom.abs_diff(client.top),
        },
    })
}

fn align(
    target: Rect,
    mut actual: WindowBounds,
    mut place: impl FnMut(Rect) -> Result<WindowBounds, String>,
) -> Result<(), String> {
    // WM_DPICHANGED can apply a suggested logical size *inside* SetWindowPos.
    // Re-read the actual client surface before exposing it; never fit the image
    // to an accidentally doubled window. The second move uses the settled DPI.
    for _ in 0..3 {
        let WindowBounds { outer, client } = actual;
        if client == target {
            return Ok(());
        }
        actual = place(Rect {
            x: target.x + (outer.x - client.x),
            y: target.y + (outer.y - client.y),
            width: target.width + outer.width.saturating_sub(client.width),
            height: target.height + outer.height.saturating_sub(client.height),
        })?;
    }
    if actual.client == target {
        return Ok(());
    }
    Err(format!(
        "Capture surface does not match the desktop: {:?} / {:?}",
        actual.client, target
    ))
}

pub(crate) fn position_overlay(hwnd: HWND, bounds: Rect) -> Result<(), String> {
    let _dpi = DpiScope::enter()?;
    align(bounds, measure(hwnd)?, |r| {
        // Deliberately synchronous: submit position and dimensions as ONE physical
        // rect. No SWP_ASYNCWINDOWPOS or logical conversions between monitors.
        let ok = unsafe {
            SetWindowPos(
                hwnd,
                null_mut(),
                r.x,
                r.y,
                r.width as i32,
                r.height as i32,
                SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER,
            )
        };
        if ok == 0 {
            return Err(last_error("SetWindowPos"));
        }
        measure(hwnd)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn plain(rect: Rect) -> WindowBounds {
        WindowBounds {
            outer: rect,
            client: rect,
        }
    }
    const INITIAL: Rect = Rect {
        x: 220,
        y: 170,
        width: 800,
        height: 600,
    };

    #[test]
    fn mixed_4k_1080p_dpi_change_does_not_double_or_shift_the_overlay() {
        for (x, y) in [(-1920, 0), (0, -540), (-3840, -1080)] {
            let desktop = Rect {
                x,
                y,
                width: 5760,
                height: 2160,
            };
            let mut attempts = 0;
            align(desktop, plain(INITIAL), |requested| {
                assert_eq!(requested, desktop);
                attempts += 1;
                Ok(plain(if attempts == 1 {
                    Rect {
                        x: x / 2,
                        y: 0,
                        width: 11520,
                        height: 4320,
                    }
                } else {
                    requested
                }))
            })
            .unwrap();
            assert_eq!(attempts, 2);
        }
    }

    #[test]
    fn corrects_insets_but_never_accepts_a_stale_or_clamped_rect() {
        let outer = Rect {
            x: 216,
            y: 166,
            width: 808,
            height: 608,
        };
        let actual = WindowBounds {
            outer,
            client: INITIAL,
        };
        let target = Rect {
            x: -1920,
            y: -1080,
            width: 3840,
            height: 3240,
        };
        align(target, actual, |r| {
            assert_eq!(
                r,
                Rect {
                    x: -1924,
                    y: -1084,
                    width: 3848,
                    height: 3248
                }
            );
            Ok(WindowBounds {
                outer: r,
                client: target,
            })
        })
        .unwrap();
        assert!(align(target, plain(INITIAL), |_| Ok(plain(INITIAL))).is_err());
        align(target, plain(target), |_| panic!("unnecessary resize")).unwrap();
    }
}
