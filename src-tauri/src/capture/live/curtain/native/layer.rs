//! Per-pixel-alpha layers share the curtain's input policy and lifetime, not its
//! opacity. A single UpdateLayeredWindow commits new pixels and bounds together.
use super::{last_error, register, DpiScope, Windows, CLASS, STYLE};
use crate::capture::desktop::Rect;
use std::{
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT, SIZE},
    Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW,
        GdiFlush, SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER,
        ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DEFAULT_CHARSET,
        DIB_RGB_COLORS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, HBITMAP, HDC, HGDIOBJ, TRANSPARENT,
    },
    UI::WindowsAndMessaging::{
        CreateWindowExW, SetWindowPos, UpdateLayeredWindow, SWP_NOACTIVATE, SWP_NOMOVE,
        SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_SHOWWINDOW, ULW_ALPHA, WS_POPUP,
    },
};

// The owning Windows guard outlives every call dispatched to the UI thread.
#[derive(Clone, Copy)]
pub(in super::super) struct Layer {
    id: usize,
    bar: usize,
}

impl Windows {
    pub(in super::super) fn layer(&mut self, bar: usize) -> Result<Layer, String> {
        let _dpi = DpiScope::enter()?;
        let instance = register(bar as HWND)?;
        // No color in USERDATA: this is a hidden, dynamically sized pane.
        let hwnd = unsafe {
            CreateWindowExW(
                STYLE,
                CLASS,
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(last_error("CreateWindowExW"));
        }
        self.0.push(hwnd as usize);
        Ok(Layer {
            id: hwnd as usize,
            bar,
        })
    }
}

struct Bitmap {
    dc: HDC,
    handle: HBITMAP,
    previous: HGDIOBJ,
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            if !self.handle.is_null() {
                DeleteObject(self.handle);
            }
            if !self.dc.is_null() {
                DeleteDC(self.dc);
            }
        }
    }
}

impl Layer {
    pub(in super::super) fn image(self, rect: Rect, bgra: &[u8]) -> Result<(), String> {
        self.paint(rect, |_, pixels| pixels.copy_from_slice(bgra))
    }

    pub(in super::super) fn text(self, rect: Rect, text: &str) -> Result<(), String> {
        let label: Vec<_> = text.encode_utf16().take(100).collect();
        self.paint(rect, |dc, pixels| unsafe {
            let font = CreateFontW(
                -(rect.height as i32 * 2 / 3),
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                0,
                0,
                ANTIALIASED_QUALITY.into(),
                0,
                windows_sys::w!("Microsoft YaHei UI"),
            );
            let old = if font.is_null() {
                null_mut()
            } else {
                SelectObject(dc, font)
            };
            let mut bounds = RECT {
                right: rect.width as i32,
                bottom: rect.height as i32,
                ..Default::default()
            };
            SetTextColor(dc, 0xffffff);
            SetBkMode(dc, TRANSPARENT as i32);
            DrawTextW(
                dc,
                label.as_ptr(),
                label.len() as i32,
                &mut bounds,
                DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
            if !old.is_null() {
                SelectObject(dc, old);
            }
            if !font.is_null() {
                DeleteObject(font);
            }
            GdiFlush();
            // Grayscale antialiasing of white on black is the premultiplied mask.
            for pixel in pixels.chunks_exact_mut(4) {
                pixel[3] = pixel[0];
            }
        })
    }

    fn paint(self, rect: Rect, draw: impl FnOnce(HDC, &mut [u8])) -> Result<(), String> {
        let _dpi = DpiScope::enter()?;
        let size = SIZE {
            cx: rect.width as i32,
            cy: rect.height as i32,
        };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the top-down 32-bit DIB has an exact four-byte pixel pitch.
        // The DC and its selected bitmap remain alive for the entire update.
        unsafe {
            let mut dib = Bitmap {
                dc: CreateCompatibleDC(null_mut()),
                handle: null_mut(),
                previous: null_mut(),
            };
            if dib.dc.is_null() {
                return Err(last_error("CreateCompatibleDC"));
            }
            let mut bits = null_mut();
            dib.handle = CreateDIBSection(dib.dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if dib.handle.is_null() || bits.is_null() {
                return Err(last_error("CreateDIBSection"));
            }
            dib.previous = SelectObject(dib.dc, dib.handle);
            if dib.previous.is_null() {
                return Err(last_error("SelectObject"));
            }
            let len = rect.width as usize * rect.height as usize * 4;
            bits.write_bytes(0, len);
            draw(dib.dc, std::slice::from_raw_parts_mut(bits.cast(), len));
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let dest = POINT {
                x: rect.x,
                y: rect.y,
            };
            let hwnd = self.id as HWND;
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &dest,
                &size,
                dib.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(last_error("UpdateLayeredWindow"));
            }
            let flags =
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOMOVE | SWP_NOSIZE;
            if SetWindowPos(hwnd, self.bar as HWND, 0, 0, 0, 0, flags) == 0 {
                return Err(last_error("SetWindowPos"));
            }
        }
        Ok(())
    }
}
