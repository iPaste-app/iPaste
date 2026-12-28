#[path = "duplication.rs"]
mod duplication;
#[path = "pixels.rs"]
mod pixels;
#[path = "pointer.rs"]
mod pointer;
use pixels::copy_bgra;
#[path = "overlay.rs"]
mod overlay;
pub(crate) use overlay::{configure_overlay, monitor_scales, position_overlay};
#[path = "regions.rs"]
mod regions;
pub(crate) use regions::WindowRegions;
#[path = "still.rs"]
mod still;

use super::{Desktop, Rect};
use image::RgbaImage;
use std::{
    cell::Cell,
    io,
    mem::size_of,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, POINT, RECT},
    Graphics::{
        Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
        Gdi::{
            BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject,
            EnumDisplayMonitors, GdiFlush, GetDC, ReleaseDC, SelectObject, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR,
            SRCCOPY,
        },
    },
    UI::{
        HiDpi::{
            SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        },
        WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetLayeredWindowAttributes, GetPhysicalCursorPos,
            GetShellWindow, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible, GWL_EXSTYLE,
            LWA_ALPHA, WS_EX_LAYERED, WS_EX_TRANSPARENT,
        },
    },
};

fn last_error(api: &str) -> String {
    format!("{api}: {}", io::Error::last_os_error())
}

// Workers may be reused by Tauri. Never change the process DPI policy or leave
// the calling thread in a different context, even when native calls fail.
struct DpiScope(DPI_AWARENESS_CONTEXT);

impl DpiScope {
    fn enter() -> Result<Self, String> {
        for mode in [
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE,
        ] {
            let previous = unsafe { SetThreadDpiAwarenessContext(mode) };
            if !previous.is_null() {
                return Ok(Self(previous));
            }
        }
        Err(last_error("SetThreadDpiAwarenessContext"))
    }
}

impl Drop for DpiScope {
    fn drop(&mut self) {
        unsafe { SetThreadDpiAwarenessContext(self.0) };
    }
}

fn monitors() -> Result<Vec<Rect>, String> {
    unsafe extern "system" fn visit(_: HMONITOR, _: HDC, rect: *mut RECT, data: LPARAM) -> i32 {
        let r = unsafe { *rect };
        if let Some(screen) = Rect::from_edges(r.left, r.top, r.right, r.bottom) {
            // EnumDisplayMonitors calls us synchronously with our Vec as LPARAM.
            unsafe { &mut *(data as *mut Vec<Rect>) }.push(screen);
        }
        1
    }
    let mut screens = Vec::new();
    let data = (&mut screens as *mut Vec<Rect>) as LPARAM;
    if unsafe { EnumDisplayMonitors(null_mut(), null(), Some(visit), data) } == 0 {
        return Err(last_error("EnumDisplayMonitors"));
    }
    Ok(screens)
}

fn window_frame(hwnd: HWND) -> Option<Rect> {
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || hwnd == GetShellWindow() {
            return None;
        }
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if style & WS_EX_LAYERED != 0 {
            let (mut alpha, mut flags) = (0, 0);
            if style & WS_EX_TRANSPARENT != 0
                || (GetLayeredWindowAttributes(hwnd, null_mut(), &mut alpha, &mut flags) != 0
                    && flags & LWA_ALPHA != 0
                    && alpha == 0)
            {
                return None;
            }
        }
        let mut class = [0u16; 32];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        if ["Progman", "WorkerW"].iter().any(|name| {
            class[..len as usize]
                .iter()
                .copied()
                .eq(name.encode_utf16())
        }) {
            return None;
        }

        // Windows on other virtual desktops can still have WS_VISIBLE set.
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        ) >= 0
            && cloaked != 0
        {
            return None;
        }
        // Prefer the visible frame over the invisible resize borders in GetWindowRect.
        let mut rect = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        ) < 0
            && GetWindowRect(hwnd, &mut rect) == 0
        {
            return None;
        }
        Rect::from_edges(rect.left, rect.top, rect.right, rect.bottom)
    }
}

pub(super) fn layout() -> Result<Desktop, String> {
    let mut desktop = screen_layout()?;
    read_windows(&mut desktop, None)?;
    Ok(desktop)
}

pub(crate) fn screen_layout() -> Result<Desktop, String> {
    let _dpi = DpiScope::enter()?;
    let monitors = monitors()?;
    let mut cursor = POINT::default();
    if unsafe { GetPhysicalCursorPos(&mut cursor) } == 0 {
        return Err(last_error("GetPhysicalCursorPos"));
    }
    Desktop::from_parts(monitors, vec![], (cursor.x, cursor.y))
}

// Only still screenshots need child geometry. Collect it while GDI reads
// the same desktop, not before the first pixel can be captured.
pub(crate) fn capture_still(
    desktop: &mut Desktop,
    cursor: bool,
) -> Result<(RgbaImage, Vec<WindowRegions>), String> {
    desktop.bounds.validate()?;
    let started = std::time::Instant::now();
    let pending = still::begin(desktop.bounds, cursor);
    let mut regions = Vec::new();
    read_windows(desktop, Some(&mut regions))?;
    let geometry = started.elapsed();
    let image = match pending {
        Some(reply) => reply.recv().map_err(|_| "Capture worker closed")??,
        None => capture(desktop.bounds, cursor)?,
    };
    if cfg!(debug_assertions) {
        eprintln!(
            "[capture] still: geometry={} ms, frame total={} ms",
            geometry.as_millis(),
            started.elapsed().as_millis()
        );
    }
    Ok((image, regions))
}

fn read_windows(
    desktop: &mut Desktop,
    mut regions: Option<&mut Vec<WindowRegions>>,
) -> Result<(), String> {
    unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
        if let Some(rect) = window_frame(hwnd) {
            // Keep EnumWindows' Z order. The Vec outlives the synchronous enumeration.
            unsafe { &mut *(data as *mut Vec<(HWND, Rect)>) }.push((hwnd, rect));
        }
        1
    }
    let _dpi = DpiScope::enter()?;
    let mut windows = Vec::new();
    let data = (&mut windows as *mut Vec<(HWND, Rect)>) as LPARAM;
    if unsafe { EnumWindows(Some(visit), data) } == 0 {
        return Err(last_error("EnumWindows"));
    }
    for (hwnd, bounds) in windows {
        let Some(index) = desktop.add_window(bounds) else {
            continue;
        };
        let Some(groups) = regions.as_mut() else {
            continue;
        };
        if let Some(group) = WindowRegions::read(hwnd, index, bounds, desktop.windows[index]) {
            groups.push(group);
        }
    }
    Ok(())
}

struct ScreenDc(HDC);

impl Drop for ScreenDc {
    fn drop(&mut self) {
        unsafe { ReleaseDC(null_mut(), self.0) };
    }
}

// A top-down 32-bit DIB has tightly packed rows. Keep the memory DC, its
// selected bitmap and its mapped bits on the same thread for their lifetime.
struct Surface {
    size: (u32, u32),
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u8,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            DeleteDC(self.dc);
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
    }
}

impl Surface {
    fn new(screen: &ScreenDc, size: (u32, u32)) -> Result<Self, String> {
        let dc = unsafe { CreateCompatibleDC(screen.0) };
        if dc.is_null() {
            return Err(last_error("CreateCompatibleDC"));
        }
        let mut surface = Self {
            size,
            dc,
            bitmap: null_mut(),
            previous: null_mut(),
            bits: null_mut(),
        };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.0 as i32,
                biHeight: -(size.1 as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        unsafe {
            surface.bitmap =
                CreateDIBSection(screen.0, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if surface.bitmap.is_null() || bits.is_null() {
                return Err(last_error("CreateDIBSection"));
            }
            surface.previous = SelectObject(dc, surface.bitmap);
            if surface.previous.is_null() {
                return Err(last_error("SelectObject"));
            }
            surface.bits = bits.cast();
            // GDI may leave the reserved byte of each BGRX pixel untouched.
            surface
                .bits
                .write_bytes(0, size.0 as usize * size.1 as usize * 4);
        }
        Ok(surface)
    }

    fn read(
        &mut self,
        screen: &ScreenDc,
        area: Rect,
        cursor: bool,
        output: &mut RgbaImage,
    ) -> Result<(), String> {
        assert_eq!(self.size, (area.width, area.height));
        // Even a failed blit may have queued writes to part of the surface.
        // Synchronize before taking the exclusive slice, then wipe it on all exits.
        let result = self.blit(screen, area, cursor);
        let flushed = unsafe { GdiFlush() };
        let len = area.width as usize * area.height as usize * 4;
        let pixels = FramePixels(unsafe { std::slice::from_raw_parts_mut(self.bits, len) });
        result?;
        if flushed == 0 {
            return Err(last_error("GdiFlush"));
        }
        copy_bgra(pixels.0, area.width as usize * 4, output);
        Ok(())
    }

    fn blit(&self, screen: &ScreenDc, area: Rect, cursor: bool) -> Result<(), String> {
        let screens = monitors()?;
        let mut copied = false;
        for part in screens.iter().filter_map(|s| s.intersection(area)) {
            let ok = unsafe {
                BitBlt(
                    self.dc,
                    part.x - area.x,
                    part.y - area.y,
                    part.width as i32,
                    part.height as i32,
                    screen.0,
                    part.x,
                    part.y,
                    SRCCOPY | CAPTUREBLT,
                )
            };
            if ok == 0 {
                return Err(last_error("BitBlt"));
            }
            copied = true;
            if part == area {
                break;
            }
        }
        if !copied {
            return Err("Capture area is outside the desktop".into());
        }
        if cursor {
            if let Some(pointer) = pointer::Pointer::current()? {
                pointer.draw(self.dc, area)?;
            }
        }
        Ok(())
    }
}

// Reuse the allocation, never the screenshot. The DIB starts cleared and is
// cleared again before it can be cached, including any gaps between monitors.
struct FramePixels<'a>(&'a mut [u8]);

impl Drop for FramePixels<'_> {
    fn drop(&mut self) {
        self.0.fill(0);
    }
}

pub(super) fn capture(area: Rect, cursor: bool) -> Result<RgbaImage, String> {
    capture_cached(area, cursor, 16 * 1024 * 1024, None)
}

// A dedicated live worker exits on finish. Its cleared DIB can stay
// allocated for a 4K selection without raising the idle pool's memory ceiling.
pub(super) fn live_frame(area: Rect, cursor: bool) -> Result<RgbaImage, String> {
    capture_cached(area, cursor, 40 * 1024 * 1024, None)
}

fn capture_cached(
    area: Rect,
    cursor: bool,
    budget: usize,
    spare: Option<RgbaImage>,
) -> Result<RgbaImage, String> {
    thread_local! {
        static LAST_SURFACE: Cell<Option<Surface>> = const { Cell::new(None) };
    }
    let _dpi = DpiScope::enter()?;
    let dc = unsafe { GetDC(null_mut()) };
    if dc.is_null() {
        return Err(last_error("GetDC"));
    }
    let screen = ScreenDc(dc);
    let size = (area.width, area.height);
    let mut surface = match LAST_SURFACE.take() {
        Some(surface) if surface.size == size => surface,
        _ => Surface::new(&screen, size)?,
    };
    let mut frame = spare.unwrap_or_else(|| RgbaImage::new(area.width, area.height));
    surface.read(&screen, area, cursor, &mut frame)?;
    // Bound idle memory on thread pools. Discard failed DCs and large one-off shots.
    if frame.as_raw().len() <= budget {
        LAST_SURFACE.set(Some(surface));
    }
    Ok(frame)
}

// A duplication session belongs to the active capture thread only. Do not
// change the existing still/scroll backends or hold a display across pauses.
pub(crate) struct VideoSource {
    area: Rect,
    cursor: bool,
    cursor_surface: Option<Surface>,
    duplication: Option<duplication::Duplication>,
    _dpi: DpiScope,
}

impl VideoSource {
    pub(crate) fn open(area: Rect, cursor: bool) -> Result<Self, String> {
        area.validate()?;
        let _dpi = DpiScope::enter()?;
        let duplication = duplication::Duplication::open(area).ok();
        Ok(Self {
            area,
            cursor,
            cursor_surface: None,
            duplication,
            _dpi,
        })
    }

    pub(crate) fn read(&mut self, spare: Option<RgbaImage>) -> Result<RgbaImage, String> {
        let area = self.area;
        let mut spare = spare.and_then(|frame| {
            if frame.dimensions() == (area.width, area.height) {
                return Some(frame);
            }
            // H.264 may trim a trailing column/row in-place for chroma alignment.
            // Restore the original dimensions without reallocating the whole frame.
            let mut pixels = frame.into_raw();
            let len = area.width as usize * area.height as usize * 4;
            if pixels.capacity() < len {
                return None;
            }
            pixels.resize(len, 0);
            RgbaImage::from_raw(area.width, area.height, pixels)
        });
        if let Some(source) = &mut self.duplication {
            let mut image = spare
                .take()
                .unwrap_or_else(|| RgbaImage::new(area.width, area.height));
            let read = source.read(&mut image).and_then(|()| {
                if self.cursor {
                    if let Some(pointer) = pointer::Pointer::current()? {
                        pointer.overlay(area, &mut image, &mut self.cursor_surface)?;
                    }
                }
                Ok::<_, String>(())
            });
            if read.is_ok() {
                return Ok(image);
            }
            // Do not keep attempting a lost device every tick. GDI overwrites
            // the complete target; never emit a partially updated DXGI texture.
            self.duplication = None;
            spare = Some(image);
        }
        capture_cached(area, self.cursor, 40 * 1024 * 1024, spare)
    }
}

#[test]
fn gdi_copy_ignores_reserved_alpha_and_clears_the_cache() {
    let mut bits = [9, 8, 7, 0, 1, 2, 3, 127];
    let mut frame = RgbaImage::new(2, 1);
    copy_bgra(FramePixels(&mut bits).0, 8, &mut frame);
    assert_eq!(bits, [0; 8]);
    assert_eq!(frame.into_raw(), [7, 8, 9, 255, 3, 2, 1, 255]);
}

#[test]
fn partially_written_dib_is_cleared_without_copying() {
    let mut bits = [0, 1, 2, 3, 0, 0, 0, 0];
    drop(FramePixels(&mut bits));
    assert_eq!(bits, [0; 8]);
}
