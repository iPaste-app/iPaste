//! Window candidates are tied to one Z-ordered top-level frame. Coordinates
//! stay in physical desktop pixels, including negative monitor origins.
use super::{window_frame, DpiScope, Rect};
use serde::Serialize;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    UI::WindowsAndMessaging::{
        EnumChildWindows, GetClassNameW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
    },
};

#[path = "automation.rs"]
mod automation;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Browser,
    Taskbar,
    Explorer,
}

#[derive(Clone, Copy)]
struct Target {
    hwnd: usize,
    pid: u32,
    kind: Kind,
    original: Rect,
    clipped: Rect,
}

#[derive(Clone, Serialize)]
pub(crate) struct WindowRegions {
    pub(crate) index: usize,
    areas: Vec<Rect>,
    pub(crate) probe: bool,
    // The page can ask about an index, never supply its own HWND or PID.
    #[serde(skip)]
    target: Target,
}

fn class(hwnd: HWND) -> String {
    let mut name = [0u16; 80];
    let len = unsafe { GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32) };
    String::from_utf16_lossy(&name[..len as usize])
}

fn process(hwnd: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid
}

fn kind(hwnd: HWND) -> Option<Kind> {
    match class(hwnd).as_str() {
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" => Some(Kind::Taskbar),
        "CabinetWClass" | "ExploreWClass" => Some(Kind::Explorer),
        "MozillaWindowClass" | "IEFrame" => Some(Kind::Browser),
        name if name.starts_with("Chrome_WidgetWin_") => Some(Kind::Browser),
        _ => None,
    }
}

impl WindowRegions {
    pub(super) fn read(hwnd: HWND, index: usize, original: Rect, clipped: Rect) -> Option<Self> {
        let kind = kind(hwnd)?;
        let target = Target {
            hwnd: hwnd as usize,
            pid: process(hwnd),
            kind,
            original,
            clipped,
        };
        let mut scan = Children {
            target,
            areas: vec![],
            remaining: 192,
        };
        // SAFETY: EnumChildWindows is synchronous; the stack-owned scan lives
        // across the entire enumeration. No window messages or text requests.
        unsafe { EnumChildWindows(hwnd, Some(visit), (&raw mut scan) as LPARAM) };
        let probe = scan.areas.is_empty() && kind != Kind::Explorer && target.pid != 0;
        (probe || !scan.areas.is_empty()).then_some(Self {
            index,
            areas: scan.areas,
            probe,
            target,
        })
    }

    pub(crate) fn refine(&self) -> Vec<Rect> {
        let Ok(_dpi) = DpiScope::enter() else {
            return vec![];
        };
        let target = self.target;
        let hwnd = target.hwnd as HWND;
        let unchanged = || {
            process(hwnd) == target.pid
                && kind(hwnd) == Some(target.kind)
                && window_frame(hwnd) == Some(target.original)
        };
        if !self.probe || !unchanged() {
            return vec![];
        }
        let areas = automation::regions(target);
        if unchanged() {
            areas
        } else {
            vec![]
        }
    }
}

struct Children {
    target: Target,
    areas: Vec<Rect>,
    remaining: u32,
}

unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
    let scan = unsafe { &mut *(data as *mut Children) };
    if scan.remaining == 0 || scan.areas.len() >= 12 {
        return 0;
    }
    scan.remaining -= 1;
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        return 1;
    }
    let matched = match scan.target.kind {
        Kind::Browser => matches!(
            class(hwnd).as_str(),
            "Chrome_RenderWidgetHostHWND" | "Internet Explorer_Server"
        ),
        Kind::Taskbar => class(hwnd) == "TrayNotifyWnd",
        Kind::Explorer => matches!(
            class(hwnd).as_str(),
            "SHELLDLL_DefView" | "SysTreeView32" | "DirectUIHWND"
        ),
    };
    let mut r = RECT::default();
    if matched && unsafe { GetWindowRect(hwnd, &mut r) } != 0 {
        if let Some(rect) = Rect::from_edges(r.left, r.top, r.right, r.bottom) {
            if scan.target.kind == Kind::Taskbar {
                scan.areas = split_tray(scan.target.clipped, rect);
                if !scan.areas.is_empty() {
                    return 0;
                }
            } else {
                add_content(&mut scan.areas, scan.target.clipped, rect);
            }
        }
    }
    1
}

fn add_content(areas: &mut Vec<Rect>, bounds: Rect, region: Rect) {
    let Some(r) = bounds.intersection(region) else {
        return;
    };
    // Ignore tiny chrome controls and duplicate full-client resize borders.
    if r.width < 96 || r.height < 64 || (bounds.width - r.width < 8 && bounds.height - r.height < 8)
    {
        return;
    }
    if !areas.contains(&r) {
        areas.push(r);
    }
}

// Extend the notification container to its nearest edge. This includes the
// show-desktop strip, start button and padding without guessing any widths.
fn split_tray(bar: Rect, tray: Rect) -> Vec<Rect> {
    let Some(tray) = bar.intersection(tray) else {
        return vec![];
    };
    let horizontal = bar.width >= bar.height;
    let (start, end, near, far) = if horizontal {
        (bar.x, bar.right(), tray.x, tray.right())
    } else {
        (bar.y, bar.bottom(), tray.y, tray.bottom())
    };
    let cut = if start.abs_diff(near) < end.abs_diff(far) {
        far
    } else {
        near
    };
    if cut.abs_diff(start) < 16 || end.abs_diff(cut) < 16 {
        return vec![];
    }
    if horizontal {
        vec![
            Rect {
                width: cut.abs_diff(start),
                ..bar
            },
            Rect {
                x: cut,
                width: end.abs_diff(cut),
                ..bar
            },
        ]
    } else {
        vec![
            Rect {
                height: cut.abs_diff(start),
                ..bar
            },
            Rect {
                y: cut,
                height: end.abs_diff(cut),
                ..bar
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_regions_use_the_actual_boundary_and_include_edge_padding() {
        let bar = Rect {
            x: -1920,
            y: 1032,
            width: 1920,
            height: 48,
        };
        let tray = Rect {
            x: -307,
            y: 1034,
            width: 300,
            height: 44,
        };
        assert_eq!(
            split_tray(bar, tray),
            [
                Rect { width: 1613, ..bar },
                Rect {
                    x: -307,
                    width: 307,
                    ..bar
                }
            ]
        );
        let vertical = Rect {
            x: 0,
            y: -1080,
            width: 64,
            height: 1080,
        };
        let top = Rect {
            y: -1075,
            height: 195,
            ..vertical
        };
        assert_eq!(
            split_tray(vertical, top),
            [
                Rect {
                    height: 200,
                    ..vertical
                },
                Rect {
                    y: -880,
                    height: 880,
                    ..vertical
                }
            ]
        );
        assert!(split_tray(bar, bar).is_empty());
        assert!(split_tray(bar, top).is_empty());
    }

    #[test]
    fn child_rectangles_are_clipped_deduplicated_and_ignore_window_borders() {
        let window = Rect {
            x: -620,
            y: 10,
            width: 570,
            height: 800,
        };
        let page = Rect {
            x: -680,
            y: 140,
            width: 630,
            height: 700,
        };
        let mut areas = Vec::new();
        for r in [
            page,
            page,
            Rect {
                height: 797,
                ..window
            },
            Rect {
                width: 15,
                ..window
            },
        ] {
            add_content(&mut areas, window, r);
        }
        assert_eq!(
            areas,
            [Rect {
                y: 140,
                height: 670,
                ..window
            }]
        );
    }
}
