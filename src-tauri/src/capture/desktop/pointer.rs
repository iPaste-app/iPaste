//! Let Windows draw the real pointer (including monochrome XOR cursors). For
//! DXGI, composite just the icon footprint, not a second full desktop capture.
use super::{last_error, FramePixels, Rect, ScreenDc, Surface};
use image::RgbaImage;
use std::{mem::size_of, ptr::null_mut, slice};
use windows_sys::Win32::{
    Graphics::Gdi::{DeleteObject, GdiFlush, GetDC, GetObjectW, BITMAP, HDC},
    UI::WindowsAndMessaging::{
        DrawIconEx, GetCursorInfo, GetIconInfo, CURSORINFO, CURSOR_SHOWING, DI_NORMAL, ICONINFO,
    },
};

pub(super) struct Pointer {
    cursor: CURSORINFO,
    icon: ICONINFO,
}

impl Drop for Pointer {
    fn drop(&mut self) {
        // GetIconInfo gives us bitmap ownership but the HCURSOR is borrowed.
        for bitmap in [self.icon.hbmColor, self.icon.hbmMask] {
            if !bitmap.is_null() {
                unsafe { DeleteObject(bitmap) };
            }
        }
    }
}

impl Pointer {
    pub(super) fn current() -> Result<Option<Self>, String> {
        let mut cursor = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetCursorInfo(&mut cursor) } == 0 {
            return Err(last_error("GetCursorInfo"));
        }
        if cursor.flags != CURSOR_SHOWING || cursor.hCursor.is_null() {
            return Ok(None);
        }
        let mut icon = ICONINFO::default();
        if unsafe { GetIconInfo(cursor.hCursor, &mut icon) } == 0 {
            return Err(last_error("GetIconInfo"));
        }
        Ok(Some(Self { cursor, icon }))
    }

    fn origin(&self) -> (i32, i32) {
        (
            self.cursor
                .ptScreenPos
                .x
                .saturating_sub_unsigned(self.icon.xHotspot),
            self.cursor
                .ptScreenPos
                .y
                .saturating_sub_unsigned(self.icon.yHotspot),
        )
    }

    pub(super) fn draw(&self, dc: HDC, area: Rect) -> Result<(), String> {
        let (x, y) = self.origin();
        let drawn = unsafe {
            DrawIconEx(
                dc,
                x.saturating_sub(area.x),
                y.saturating_sub(area.y),
                self.cursor.hCursor,
                0,
                0,
                0,
                null_mut(),
                DI_NORMAL,
            )
        };
        if drawn == 0 {
            return Err(last_error("DrawIconEx"));
        }
        Ok(())
    }

    fn bounds(&self) -> Result<Rect, String> {
        let mono = self.icon.hbmColor.is_null();
        let handle = if mono {
            self.icon.hbmMask
        } else {
            self.icon.hbmColor
        };
        let mut bitmap = BITMAP::default();
        let bytes = size_of::<BITMAP>() as i32;
        if unsafe { GetObjectW(handle, bytes, (&raw mut bitmap).cast()) } != bytes {
            return Err(last_error("GetObjectW"));
        }
        let (x, y) = self.origin();
        let width = bitmap.bmWidth.unsigned_abs();
        // A monochrome bitmap stores the AND and XOR masks one above the other.
        let height = bitmap.bmHeight.unsigned_abs() / if mono { 2 } else { 1 };
        if !(1..=1024).contains(&width) || !(1..=1024).contains(&height) {
            return Err("Unexpected cursor dimensions".into());
        }
        Ok(Rect {
            x,
            y,
            width,
            height,
        })
    }

    pub(super) fn overlay(
        &self,
        area: Rect,
        target: &mut RgbaImage,
        cache: &mut Option<Surface>,
    ) -> Result<(), String> {
        let icon = self.bounds()?;
        let Some(visible) = icon.intersection(area) else {
            return Ok(());
        };
        let size = (icon.width, icon.height);
        if cache.as_ref().is_none_or(|surface| surface.size != size) {
            let screen = unsafe { GetDC(null_mut()) };
            if screen.is_null() {
                return Err(last_error("GetDC"));
            }
            *cache = Some(Surface::new(&ScreenDc(screen), size)?);
        }
        let surface = cache.as_mut().unwrap();
        let len = icon.width as usize * icon.height as usize * 4;
        // SAFETY: a top-down 32-bit DIB of exactly `size`. The two CPU access
        // windows never overlap GDI drawing, and GdiFlush completes that work.
        {
            let dib = unsafe { slice::from_raw_parts_mut(surface.bits, len) };
            transfer(target.as_raw(), area, dib, icon, visible);
        }
        let drawn = self.draw(surface.dc, icon);
        let flushed = unsafe { GdiFlush() };
        let bits = FramePixels(unsafe { slice::from_raw_parts_mut(surface.bits, len) });
        drawn?;
        if flushed == 0 {
            return Err(last_error("GdiFlush"));
        }
        transfer(bits.0, icon, target.as_mut(), area, visible);
        Ok(())
    }
}

// Swapping R/B works in both directions, for arbitrary clipped icon tails.
fn transfer(src: &[u8], from: Rect, dst: &mut [u8], to: Rect, region: Rect) {
    let width = region.width as usize * 4;
    let offset = |r: Rect, row: u32| {
        ((region.y.abs_diff(r.y) + row) as usize * r.width as usize
            + region.x.abs_diff(r.x) as usize)
            * 4
    };
    for y in 0..region.height {
        let i = offset(from, y);
        let j = offset(to, y);
        let input = src[i..i + width].as_chunks::<4>().0;
        let output = dst[j..j + width].as_chunks_mut::<4>().0;
        for (&[b, g, r, _], pixel) in input.iter().zip(output) {
            *pixel = [r, g, b, 255];
        }
    }
}
