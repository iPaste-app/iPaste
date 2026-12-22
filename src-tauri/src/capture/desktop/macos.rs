use super::{Desktop, Rect};
use image::RgbaImage;
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSCursor;
use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    kCGNullWindowID, kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, CGBitmapContextCreate,
    CGColorSpace, CGContext, CGDirectDisplayID, CGDisplayBounds, CGDisplayCopyDisplayMode,
    CGDisplayMode, CGError, CGEvent, CGGetActiveDisplayList, CGImageAlphaInfo, CGMainDisplayID,
    CGPreflightScreenCaptureAccess, CGRectMakeWithDictionaryRepresentation,
    CGRequestScreenCaptureAccess, CGWindowImageOption, CGWindowListCopyWindowInfo,
    CGWindowListOption,
};

#[path = "macos/screenshot.rs"]
mod screenshot;

/// AppKit has a single point-based desktop but no single device-pixel grid on
/// mixed-DPI systems. Use tao's primary-screen cursor scale for all coordinates.
/// For a spanning overlay, divide bounds by this value and use logical window
/// position/size; tao converts Physical* using the *window's* current screen.
pub(crate) fn coordinate_scale() -> Result<f64, String> {
    let mode = CGDisplayCopyDisplayMode(CGMainDisplayID()).ok_or("No primary display mode")?;
    let width = CGDisplayMode::width(Some(&mode));
    let pixels = CGDisplayMode::pixel_width(Some(&mode));
    if width == 0 || pixels == 0 {
        return Err("Invalid primary display scale".into());
    }
    Ok(pixels as f64 / width as f64)
}

fn physical(frame: CGRect, scale: f64) -> Option<Rect> {
    let px = |v: f64| (v * scale).round() as i32;
    Rect::from_edges(
        px(frame.origin.x),
        px(frame.origin.y),
        px(frame.origin.x + frame.size.width),
        px(frame.origin.y + frame.size.height),
    )
}

fn displays(scale: f64) -> Result<Vec<(CGDirectDisplayID, Rect)>, String> {
    let mut count = 0;
    // With a null buffer the first call returns the required number of IDs.
    if unsafe { CGGetActiveDisplayList(0, std::ptr::null_mut(), &mut count) } != CGError::Success
        || count == 0
    {
        return Err("No active macOS display".into());
    }
    let mut ids = vec![0; count as usize];
    if unsafe { CGGetActiveDisplayList(count, ids.as_mut_ptr(), &mut count) } != CGError::Success {
        return Err("Could not read macOS display layout".into());
    }
    let mut displays = Vec::new();
    for id in ids.into_iter().take(count as usize) {
        if let Some(rect) = physical(CGDisplayBounds(id), scale) {
            if !displays.iter().any(|&(_, r)| r == rect) {
                displays.push((id, rect));
            }
        }
    }
    Ok(displays)
}

fn windows(scale: f64) -> Result<Vec<Rect>, String> {
    let flags = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let list =
        CGWindowListCopyWindowInfo(flags, kCGNullWindowID).ok_or("WindowServer is unavailable")?;
    // CGWindowListCopyWindowInfo returns an array of string-keyed CF dictionaries
    // in front-to-back order. Check each value's concrete type before using it.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    let (layer, alpha, bounds) = unsafe { (kCGWindowLayer, kCGWindowAlpha, kCGWindowBounds) };
    Ok(list
        .iter()
        .filter_map(|window| {
            if window.get(layer)?.downcast_ref::<CFNumber>()?.as_i32()? != 0
                || window.get(alpha)?.downcast_ref::<CFNumber>()?.as_f64()? <= 0.0
            {
                return None;
            }
            let value = window.get(bounds)?;
            let dict = value.downcast_ref::<CFDictionary>()?;
            let mut frame = CGRect::ZERO;
            if !unsafe { CGRectMakeWithDictionaryRepresentation(Some(dict), &mut frame) } {
                return None;
            }
            physical(frame, scale)
        })
        .collect())
}

fn pointer() -> Result<CGPoint, String> {
    let event = CGEvent::new(None).ok_or("Could not query the macOS cursor")?;
    Ok(CGEvent::location(Some(&event)))
}

pub(super) fn layout() -> Result<Desktop, String> {
    let scale = coordinate_scale()?;
    let monitors = displays(scale)?.into_iter().map(|(_, rect)| rect).collect();
    let point = pointer()?;
    let cursor = (
        (point.x * scale).round() as i32,
        (point.y * scale).round() as i32,
    );
    Desktop::from_parts(monitors, windows(scale)?, cursor)
}

// The WindowServer uses top-left origins; a Quartz bitmap context uses bottom-left.
fn destination(area: Rect, part: Rect) -> CGRect {
    CGRect::new(
        CGPoint::new(
            f64::from(part.x - area.x),
            f64::from(area.bottom() - part.bottom()),
        ),
        CGSize::new(part.width.into(), part.height.into()),
    )
}

pub(super) fn capture(area: Rect, cursor: bool) -> Result<RgbaImage, String> {
    autoreleasepool(|_| {
        if objc2::available!(macos = 10.15)
            && !CGPreflightScreenCaptureAccess()
            && !CGRequestScreenCaptureAccess()
        {
            return Err("Allow iPaste in System Settings > Privacy & Security > Screen Recording, then reopen the app".into());
        }
        let scale = coordinate_scale()?;
        let displays = displays(scale)?;
        let parts: Vec<_> = displays
            .iter()
            .filter_map(|&(id, screen)| {
                let part = screen.intersection(area)?;
                Some((id, screen, part))
            })
            .collect();
        if parts.is_empty() {
            return Err("Capture area is outside the desktop".into());
        }
        let mut frame = RgbaImage::new(area.width, area.height);
        let space = CGColorSpace::new_device_rgb().ok_or("Could not create an RGB color space")?;
        // Context never escapes this scope or outlives the RGBA allocation.
        let context = unsafe {
            CGBitmapContextCreate(
                frame.as_mut_ptr().cast(),
                area.width as usize,
                area.height as usize,
                8,
                area.width as usize * 4,
                Some(&space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        }
        .ok_or("Could not create a capture bitmap")?;
        CGContext::set_rgb_fill_color(Some(&context), 0., 0., 0., 1.);
        CGContext::fill_rect(Some(&context), destination(area, area));
        if objc2::available!(macos = 14.0) {
            for (part, image) in screenshot::images(parts, scale, cursor)? {
                CGContext::draw_image(Some(&context), destination(area, part), Some(&image));
            }
        } else {
            legacy_capture(&context, area, scale, cursor)?;
        }
        drop(context);
        Ok(frame)
    })
}

// SCScreenshotManager is unavailable before macOS 14. Limit deprecated calls
// to that compatibility path. Round outward to whole points, then clip in the
// output bitmap so odd pixel origins and dimensions survive Retina capture.
#[allow(deprecated)]
fn legacy_capture(context: &CGContext, area: Rect, scale: f64, cursor: bool) -> Result<(), String> {
    use objc2_core_graphics::CGWindowListCreateImage;
    let left = (f64::from(area.x) / scale).floor();
    let top = (f64::from(area.y) / scale).floor();
    let right = (f64::from(area.right()) / scale).ceil();
    let bottom = (f64::from(area.bottom()) / scale).ceil();
    let source = CGRect::new(
        CGPoint::new(left, top),
        CGSize::new(right - left, bottom - top),
    );
    let image = CGWindowListCreateImage(
        source,
        CGWindowListOption::OptionOnScreenOnly,
        kCGNullWindowID,
        CGWindowImageOption::BestResolution,
    )
    .ok_or("WindowServer could not capture this region")?;
    let part = physical(source, scale).ok_or("Invalid capture region")?;
    CGContext::draw_image(Some(context), destination(area, part), Some(&image));
    if cursor {
        if let Some(cursor) = NSCursor::currentSystemCursor() {
            let position = pointer()?;
            let hotspot = cursor.hotSpot();
            let image = cursor.image();
            let origin = CGPoint::new(position.x - hotspot.x, position.y - hotspot.y);
            let rect =
                physical(CGRect::new(origin, image.size()), scale).ok_or("Invalid cursor size")?;
            if rect.intersection(area).is_some() {
                let image = unsafe {
                    image.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None)
                }
                .ok_or("No cursor image available")?;
                CGContext::draw_image(Some(context), destination(area, rect), Some(&image));
            }
        }
    }
    Ok(())
}
