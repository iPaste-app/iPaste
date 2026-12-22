use crate::capture::{
    desktop::{coordinate_scale, Rect},
    err,
};
use objc2_app_kit::NSWindow;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDisplayBounds, CGMainDisplayID};
use tauri::WebviewWindow;

pub(super) fn show(ink: &WebviewWindow, bar: &WebviewWindow, area: Rect) -> Result<(), String> {
    // The bar and capture share the primary display's point grid, even on a
    // secondary display with a different backing scale. AppKit's y axis is up.
    let scale = coordinate_scale()?;
    let height = CGDisplayBounds(CGMainDisplayID()).size.height;
    let frame = CGRect::new(
        CGPoint::new(
            f64::from(area.x) / scale,
            height - (f64::from(area.y) + f64::from(area.height)) / scale,
        ),
        CGSize::new(
            f64::from(area.width) / scale,
            f64::from(area.height) / scale,
        ),
    );
    let ink = ink.ns_window().map_err(err)?.cast::<NSWindow>();
    let bar = bar.ns_window().map_err(err)?.cast::<NSWindow>();
    // SAFETY: This transaction runs on the AppKit main thread. Neither NSWindow
    // reference escapes this call or outlives the corresponding WebviewWindow.
    let (ink, bar) = unsafe {
        (
            ink.as_ref().ok_or("display")?,
            bar.as_ref().ok_or("display")?,
        )
    };
    if !bar.isVisible() || bar.isMiniaturized() || bar.level() <= 1 {
        return Err("inactive".into());
    }
    // A separate floating level keeps the controls above subsequent clicks too.
    ink.setIgnoresMouseEvents(false);
    ink.setLevel(bar.level() - 1);
    ink.setFrame_display(frame, false);
    ink.orderFrontRegardless();
    if !ink.isVisible() || ink.frame() != frame {
        return Err("display".into());
    }
    Ok(())
}
