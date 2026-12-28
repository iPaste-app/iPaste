//! A wheel tick should not queue separate position, size, and monitor IPCs
//! on the same UI thread that handles the screenshot shortcut.
use super::is_pin;
use crate::capture::{
    desktop::{position_overlay, Rect},
    err,
};
use serde::Deserialize;
use tauri::WebviewWindow;
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{
        CombineRgn, CreateRectRgn, DeleteObject, GetWindowRgnBox, SetWindowRgn, RGN_ERROR, RGN_OR,
    },
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Anchor {
    Position([i32; 2]),
    Pivot([f64; 2]),
}

// A 2000 × 10 pin must not gain a 2000 × 40 invisible mouse target just
// because a 96 × 40 toolbar is attached. Use only the union of the two boxes.
fn clip_shelf(hwnd: HWND, rect: Rect, clip: Option<[Rect; 2]>) -> Result<(), String> {
    let Some(parts) = clip else {
        // Only a pin with a custom region needs a reset on collapse/menu open.
        unsafe {
            if GetWindowRgnBox(hwnd, &mut RECT::default()) != RGN_ERROR
                && SetWindowRgn(hwnd, std::ptr::null_mut(), 1) == 0
            {
                return Err("Could not restore pin bounds".into());
            }
        }
        return Ok(());
    };
    if !parts.iter().all(|r| {
        r.x >= 0
            && r.y >= 0
            && r.width > 0
            && r.height > 0
            && (r.x as u32).saturating_add(r.width) <= rect.width
            && (r.y as u32).saturating_add(r.height) <= rect.height
    }) {
        return Err("Invalid pin toolbar bounds".into());
    }
    // SAFETY: Both rectangles fit the validated window. Only the successful
    // SetWindowRgn transfers ownership of the combined region to Windows.
    unsafe {
        let [image, tools] =
            parts.map(|r| CreateRectRgn(r.x, r.y, r.x + r.width as i32, r.y + r.height as i32));
        let combined = !image.is_null()
            && !tools.is_null()
            && CombineRgn(image, image, tools, RGN_OR) != RGN_ERROR;
        if !tools.is_null() {
            DeleteObject(tools);
        }
        if !combined || SetWindowRgn(hwnd, image, 1) == 0 {
            if !image.is_null() {
                DeleteObject(image);
            }
            return Err("Could not attach pin toolbar".into());
        }
    }
    Ok(())
}

fn zoom_axis(origin: i32, old: u32, new: u32, pivot: f64, start: i32, extent: u32) -> i32 {
    let target = f64::from(origin) + (f64::from(old) - f64::from(new)) * pivot.clamp(0.0, 1.0);
    let start = f64::from(start);
    let end = start + f64::from(extent) - f64::from(new);
    target.clamp(start.min(end), start.max(end)).round() as i32
}

// All values are physical pixels. SetWindowPos preserves both focus and Z order.
#[tauri::command]
pub(crate) fn place_capture_pin(
    window: WebviewWindow,
    anchor: Anchor,
    width: u32,
    height: u32,
    clip: Option<[Rect; 2]>,
) -> Result<(), String> {
    if !is_pin(&window) || !(1..=32767).contains(&width) || !(1..=32767).contains(&height) {
        return Err("Invalid pin bounds".into());
    }
    let [x, y] = match anchor {
        Anchor::Position(position) => position,
        Anchor::Pivot([px, py]) => {
            let monitor = window
                .current_monitor()
                .map_err(err)?
                .ok_or("Pin display unavailable")?;
            let area = monitor.work_area();
            let origin = window.outer_position().map_err(err)?;
            let old = window.inner_size().map_err(err)?;
            [
                zoom_axis(
                    origin.x,
                    old.width,
                    width,
                    px,
                    area.position.x,
                    area.size.width,
                ),
                zoom_axis(
                    origin.y,
                    old.height,
                    height,
                    py,
                    area.position.y,
                    area.size.height,
                ),
            ]
        }
    };
    let rect = Rect {
        x,
        y,
        width,
        height,
    };
    let hwnd = window.hwnd().map_err(err)?.0;
    position_overlay(hwnd, rect)?;
    if matches!(anchor, Anchor::Position(_)) {
        clip_shelf(hwnd, rect, clip)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::zoom_axis;

    #[test]
    fn wheel_keeps_the_pivot_on_negative_origin_and_clamps_oversize_pins() {
        assert_eq!(zoom_axis(-700, 400, 800, 0.25, -3840, 3840), -800);
        assert_eq!(zoom_axis(-400, 400, 800, 0.0, -3840, 3840), -800);
        assert_eq!(zoom_axis(-3800, 400, 4200, 0.5, -3840, 3840), -4200);
    }
}
