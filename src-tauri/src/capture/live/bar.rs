use super::{err, Mode, Rect};
use tauri::WebviewWindow;
#[cfg(target_os = "macos")]
use tauri::{LogicalPosition as Position, LogicalSize as Size};
#[cfg(not(any(windows, target_os = "macos")))]
use tauri::{PhysicalPosition as Position, PhysicalSize as Size};

// On macOS the capture surface uses the primary display's backing scale,
// whereas tao reports each window and monitor at its own scale. Compare in
// AppKit points, rounding the edges out so even a one-pixel overlap is caught.
#[cfg(any(test, target_os = "macos"))]
fn points(r: Rect, scale: f64) -> Rect {
    let x = (f64::from(r.x) / scale).floor() as i32;
    let y = (f64::from(r.y) / scale).floor() as i32;
    Rect {
        x,
        y,
        width: x.abs_diff((f64::from(right(r)) / scale).ceil() as i32),
        height: y.abs_diff((f64::from(bottom(r)) / scale).ceil() as i32),
    }
}

pub(super) fn right(r: Rect) -> i32 {
    r.x.saturating_add_unsigned(r.width)
}
pub(super) fn bottom(r: Rect) -> i32 {
    r.y.saturating_add_unsigned(r.height)
}

pub(super) fn intersects(a: Rect, b: Rect) -> bool {
    a.x < right(b) && b.x < right(a) && a.y < bottom(b) && b.y < bottom(a)
}

pub(super) fn contains(screen: Rect, area: Rect) -> bool {
    area.x >= screen.x
        && area.y >= screen.y
        && area
            .x
            .checked_add_unsigned(area.width)
            .is_some_and(|x| x <= right(screen))
        && area
            .y
            .checked_add_unsigned(area.height)
            .is_some_and(|y| y <= bottom(screen))
}

// Windows has independent, click-through preview and hint surfaces. Anchor the
// small action strip once; growing the stitch must never move a button.
fn placement(area: Rect, screens: &[(Rect, f64)], mode: Mode) -> Option<Rect> {
    let mut fallback = None;
    let detached = cfg!(windows) && mode == Mode::Scroll;
    let scroll = !detached && mode == Mode::Scroll;
    for &(screen, scale) in screens {
        let px = |v: f64| (v * scale).round() as u32;
        let gap = px(10.0) as i32;
        let place = |width: u32, height: u32, x: i32, y: i32| {
            if width > screen.width || height > screen.height {
                return None;
            }
            Some(Rect {
                x: x.clamp(screen.x, right(screen) - width as i32),
                y: y.clamp(screen.y, bottom(screen) - height as i32),
                width,
                height,
            })
        };
        let outside = |r: &Rect| !intersects(area, *r);
        if scroll {
            let width = px(216.0);
            let height = area.height.clamp(px(292.0), px(520.0)).min(screen.height);
            if height >= px(218.0) {
                for x in [
                    right(area).saturating_add(gap),
                    area.x.saturating_sub(width as i32 + gap),
                ] {
                    if let Some(strip) = place(width, height, x, area.y).filter(outside) {
                        return Some(strip);
                    }
                }
            }
        }
        let (width, height) = if detached {
            (px(218.0), px(54.0))
        } else if scroll {
            (px(358.0), px(122.0))
        } else {
            (px(412.0), px(60.0))
        };
        let x = right(area).saturating_sub(width as i32);
        let y = bottom(area).saturating_sub(height as i32);
        for (x, y) in [
            (x, bottom(area).saturating_add(gap)),
            (x, area.y.saturating_sub(height as i32 + gap)),
            (right(area).saturating_add(gap), y),
            (area.x.saturating_sub(width as i32 + gap), y),
        ] {
            if let Some(bar) = place(width, height, x, y).filter(outside) {
                return Some(bar);
            }
        }
        // On systems without per-window exclusion, a shallow gap may be the
        // only safe place to put the controls. Still keep all actions reachable.
        if scroll {
            for y in [
                bottom(area).saturating_add(gap),
                area.y.saturating_sub(px(66.0) as i32 + gap),
            ] {
                if let Some(bar) = place(width, px(66.0), x, y).filter(outside) {
                    return Some(bar);
                }
            }
        }
        if fallback.is_none() {
            fallback = place(width, height, x.saturating_sub(gap), y.saturating_sub(gap));
        }
    }
    fallback
}

pub(super) fn show(window: &WebviewWindow, area: Rect, mode: Mode) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let area = points(area, super::super::desktop::coordinate_scale()?);
    let mut screens: Vec<_> = window
        .available_monitors()
        .map_err(err)?
        .iter()
        .map(|m| {
            let work = m.work_area();
            let rect = Rect {
                x: work.position.x,
                y: work.position.y,
                width: work.size.width,
                height: work.size.height,
            };
            #[cfg(target_os = "macos")]
            let screen = (points(rect, m.scale_factor()), 1.0);
            #[cfg(not(target_os = "macos"))]
            let screen = (rect, m.scale_factor());
            screen
        })
        .collect();
    screens.sort_by_key(|(screen, _)| !intersects(*screen, area));
    let bar = placement(area, &screens, mode).ok_or("display")?;
    // Give the foreground back to the window being scrolled. Set position
    // before size because crossing a DPI boundary can itself resize the window.
    window.hide().map_err(err)?;
    let setup = (|| {
        window.set_focusable(false).map_err(err)?;
        #[cfg(windows)]
        {
            super::super::desktop::position_overlay(window.hwnd().map_err(err)?.0, bar)?;
            window.set_content_protected(true).map_err(err)?;
        }
        #[cfg(not(windows))]
        {
            window
                .set_position(Position::new(bar.x, bar.y))
                .map_err(err)?;
            window
                .set_size(Size::new(bar.width, bar.height))
                .map_err(err)?;
        }
        Ok::<_, String>(())
    })();
    window.show().map_err(err)?;
    setup
}

pub(super) fn release(window: &WebviewWindow) {
    #[cfg(windows)]
    let _ = window.set_content_protected(false);
    let _ = window.set_focusable(true);
}

// Check the actual position, not just the requested one: a window manager can
// relocate the bar, and the selected area can span every monitor. Fail closed
// when the platform cannot exclude an overlapping bar from screen capture.
pub(super) fn check(window: &WebviewWindow, area: Rect) -> Result<(), String> {
    let p = window.outer_position().map_err(err)?;
    let s = window.outer_size().map_err(err)?;
    let bar = Rect {
        x: p.x,
        y: p.y,
        width: s.width,
        height: s.height,
    };
    #[cfg(target_os = "macos")]
    let (bar, area) = (
        points(bar, window.scale_factor().map_err(err)?),
        points(area, super::super::desktop::coordinate_scale()?),
    );
    if !intersects(area, bar) {
        return Ok(());
    }
    #[cfg(windows)]
    if protected(window.hwnd().map_err(err)?.0) {
        return Ok(());
    }
    Err("overlap".into())
}

#[cfg(windows)]
pub(super) fn protected(hwnd: windows_sys::Win32::Foundation::HWND) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    };
    let mut affinity = 0;
    // Only an affirmative response for the current bar permits skipping the
    // overlap check. An invalid or unprotected HWND cannot opt out of it.
    unsafe {
        GetWindowDisplayAffinity(hwnd, &mut affinity) != 0 && affinity == WDA_EXCLUDEFROMCAPTURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_points_use_primary_scale_for_the_area_and_local_scale_for_the_bar() {
        // Primary Retina display, and a 1x display left of it. A single
        // selected physical pixel reaches into the bar at its bottom edge.
        let selection = Rect {
            x: -2401,
            y: -1,
            width: 1601,
            height: 802,
        };
        let area = points(selection, 2.0);
        assert_eq!(
            (area.x, area.y, right(area), bottom(area)),
            (-1201, -1, -400, 401)
        );
        let bar = points(
            Rect {
                x: -1100,
                y: 400,
                width: 304,
                height: 60,
            },
            1.0,
        );
        assert!(intersects(area, bar));
        assert!(!intersects(area, Rect { y: 401, ..bar }));
        let screen = Rect {
            x: -1440,
            y: -50,
            width: 1440,
            height: 900,
        };
        let placed = placement(area, &[(points(screen, 1.0), 1.0)], Mode::Video).unwrap();
        assert!(contains(screen, placed) && !intersects(area, placed));
    }

    #[cfg(windows)]
    #[test]
    fn scroll_actions_stay_at_the_bottom_right_or_flip_above_the_selection() {
        let screen = Rect {
            x: -3840,
            y: -250,
            width: 3840,
            height: 2100,
        };
        let area = Rect {
            x: -3148,
            y: 170,
            width: 2481,
            height: 1305,
        };
        let place = |r| placement(r, &[(screen, 2.0)], Mode::Scroll).unwrap();
        let bar = place(area);
        assert_eq!((bar.width, bar.height), (436, 108));
        assert_eq!((right(bar), bar.y), (right(area), bottom(area) + 20));
        let low = Rect { y: 542, ..area };
        assert_eq!(bottom(place(low)), low.y - 20);
        assert_eq!(right(place(low)), right(low));
        let tall = Rect {
            width: 2400,
            ..screen
        };
        assert!(contains(screen, place(tall)) && !intersects(tall, place(tall)));
    }

    #[cfg(not(windows))]
    #[test]
    fn scroll_preview_tracks_either_side_or_switches_to_a_bottom_strip() {
        let screen = Rect {
            x: -3840,
            y: -250,
            width: 3840,
            height: 2100,
        };
        let pane = |area| placement(area, &[(screen, 2.0)], Mode::Scroll).unwrap();
        let left = Rect {
            width: 1600,
            height: 900,
            ..screen
        };
        let strip = pane(left);
        assert_eq!((strip.x, strip.y), (right(left) + 20, left.y));
        assert_eq!((strip.width, strip.height), (432, 900));
        let edge = Rect { x: -1620, ..left };
        assert_eq!(right(pane(edge)), edge.x - 20);
        let wide = Rect {
            height: 1600,
            ..screen
        };
        assert_eq!((pane(wide).y, pane(wide).height), (bottom(wide) + 20, 244));
        let large = Rect {
            height: 1930,
            ..screen
        };
        assert_eq!(pane(large).height, 132);
        for area in [left, edge, wide, large] {
            assert!(contains(screen, pane(area)) && !intersects(area, pane(area)));
        }
    }

    #[test]
    fn prefers_another_display_to_covering_the_selection() {
        let left = Rect {
            x: -1920,
            y: -120,
            width: 1920,
            height: 1080,
        };
        let right = Rect {
            x: 0,
            y: 0,
            width: 2560,
            height: 1390,
        };
        let screens = [(left, 1.25), (right, 1.5)];
        let bar = placement(left, &screens, Mode::Video).unwrap();
        assert!(contains(right, bar));
        assert_eq!(bar.width, 618);
        let part = Rect {
            height: 960,
            ..left
        };
        let bar = placement(part, &screens, Mode::Scroll).unwrap();
        assert!(contains(left, bar) && !intersects(part, bar));
        assert!(intersects(
            left,
            placement(left, &screens[..1], Mode::Video).unwrap()
        ));
        assert!(!contains(
            right,
            Rect {
                x: i32::MAX,
                ..right
            }
        ));
    }
}
