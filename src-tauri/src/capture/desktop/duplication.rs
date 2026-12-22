//! One physical output and one region-sized staging texture per recording worker.
//! The caller owns the per-monitor DPI scope, cursor effects and GDI fallback.
use super::Rect;
use ::windows::{
    core::Interface,
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_UNKNOWN,
            Direct3D11::{
                D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BOX,
                D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
                D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
            },
            Dxgi::{
                Common::{
                    DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_MODE_ROTATION_IDENTITY, DXGI_SAMPLE_DESC,
                },
                CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput1,
                IDXGIOutputDuplication, IDXGIResource, DXGI_ERROR_NOT_FOUND,
                DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO,
            },
            Gdi::{GetMonitorInfoW, MonitorFromRect, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONULL},
        },
    },
};
use image::RgbaImage;
use std::{
    mem, slice,
    time::{Duration, Instant},
};

fn capture_monitor(area: Rect) -> Result<(HMONITOR, RECT), String> {
    area.validate()?;
    let selection = RECT {
        left: area.x,
        top: area.y,
        right: area.right(),
        bottom: area.bottom(),
    };
    let monitor = unsafe { MonitorFromRect(&selection, MONITOR_DEFAULTTONULL) };
    let mut info = MONITORINFO {
        cbSize: mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if monitor.is_invalid() || !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        return Err("DXGI capture monitor is unavailable".into());
    }
    Ok((monitor, info.rcMonitor))
}

// The desktop's primary adapter need not drive the selected monitor.
fn find_output(
    factory: &IDXGIFactory1,
    monitor: HMONITOR,
    bounds: RECT,
) -> Result<(IDXGIAdapter1, IDXGIOutput1), String> {
    for i in 0.. {
        let adapter = match unsafe { factory.EnumAdapters1(i) } {
            Ok(adapter) => adapter,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(e) => return Err(format!("EnumAdapters1: {e}")),
        };
        for j in 0.. {
            let output = match unsafe { adapter.EnumOutputs(j) } {
                Ok(output) => output,
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                Err(e) => return Err(format!("EnumOutputs: {e}")),
            };
            let desc =
                unsafe { output.GetDesc() }.map_err(|e| format!("IDXGIOutput::GetDesc: {e}"))?;
            if !desc.AttachedToDesktop.as_bool() || desc.Monitor != monitor {
                continue;
            }
            if desc.DesktopCoordinates != bounds || desc.Rotation != DXGI_MODE_ROTATION_IDENTITY {
                return Err("DXGI output is rotated or does not match the physical monitor".into());
            }
            let output = output.cast().map_err(|e| format!("IDXGIOutput1: {e}"))?;
            return Ok((adapter, output));
        }
    }
    Err("No DXGI output for the capture monitor".into())
}

fn create_device(adapter: &IDXGIAdapter1) -> Result<(ID3D11Device, ID3D11DeviceContext), String> {
    let (mut device, mut context) = (None, None);
    unsafe {
        D3D11CreateDevice(
            adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            Default::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
    }
    .map_err(|e| format!("D3D11CreateDevice: {e}"))?;
    Ok((
        device.ok_or("Missing D3D11 device")?,
        context.ok_or("Missing D3D11 immediate context")?,
    ))
}

fn staging_texture(device: &ID3D11Device, area: Rect) -> Result<ID3D11Texture2D, String> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: area.width,
        Height: area.height,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_STAGING,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        ..Default::default()
    };
    let mut texture = None;
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) }
        .map_err(|e| format!("CreateTexture2D (staging): {e}"))?;
    texture.ok_or_else(|| "Missing D3D11 staging texture".into())
}

pub(super) struct Duplication {
    desktop: IDXGIOutputDuplication,
    staging: ID3D11Texture2D,
    context: ID3D11DeviceContext,
    factory: IDXGIFactory1,
    screen_size: (u32, u32),
    region: D3D11_BOX,
    ready: bool,
}

impl Duplication {
    pub(super) fn open(area: Rect) -> Result<Self, String> {
        let (monitor, bounds) = capture_monitor(area)?;
        // MonitorFromRect returns the largest overlap, not necessarily a containing output.
        let screen = Rect::from_edges(bounds.left, bounds.top, bounds.right, bounds.bottom)
            .ok_or("Invalid DXGI monitor bounds")?;
        if screen.intersection(area) != Some(area) {
            return Err("DXGI capture must fit on a single monitor".into());
        }
        let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }
            .map_err(|e| format!("CreateDXGIFactory1: {e}"))?;
        let (adapter, output) = find_output(&factory, monitor, bounds)?;
        let (device, context) = create_device(&adapter)?;
        let desktop = unsafe { output.DuplicateOutput(&device) }
            .map_err(|e| format!("DuplicateOutput: {e}"))?;
        let desc = unsafe { desktop.GetDesc() };
        let mode = desc.ModeDesc;
        if desc.Rotation != DXGI_MODE_ROTATION_IDENTITY
            || mode.Format != DXGI_FORMAT_B8G8R8A8_UNORM
            || (mode.Width, mode.Height) != (screen.width, screen.height)
        {
            return Err("DXGI desktop mode does not match the physical output".into());
        }
        // A monitor to the left or above the primary has a negative origin.
        // Containment makes the differences non-negative; widen before subtracting.
        let left = (i64::from(area.x) - i64::from(screen.x)) as u32;
        let top = (i64::from(area.y) - i64::from(screen.y)) as u32;
        Ok(Self {
            desktop,
            staging: staging_texture(&device, area)?,
            context,
            factory,
            screen_size: (screen.width, screen.height),
            region: D3D11_BOX {
                left,
                top,
                front: 0,
                right: left + area.width,
                bottom: top + area.height,
                back: 1,
            },
            ready: false,
        })
    }

    pub(super) fn read(&mut self, output: &mut RgbaImage) -> Result<(), String> {
        // Any failure (including ReleaseFrame or Map) invalidates timeout reuse.
        let cached = mem::take(&mut self.ready);
        let r = self.region;
        if output.dimensions() != (r.right - r.left, r.bottom - r.top) {
            return Err("DXGI readback size mismatch".into());
        }
        // Avoid querying virtualized GDI coordinates outside open's DPI scope.
        if !unsafe { self.factory.IsCurrent() }.as_bool() {
            return Err("DXGI adapter configuration changed".into());
        }
        if cached {
            // Poll, never pace the recording clock with the monitor's refresh rate.
            self.update(0)?;
        } else {
            // Pointer events can arrive before the first real desktop present.
            let deadline = Instant::now() + Duration::from_millis(40);
            loop {
                let wait = deadline
                    .saturating_duration_since(Instant::now())
                    .as_millis() as u32;
                if wait == 0 {
                    return Err("No initial DXGI desktop image".into());
                }
                if self.update(wait)? {
                    break;
                }
            }
        }
        self.readback(output)?;
        self.ready = true;
        Ok(())
    }

    // False means the desktop did not change; no other failure may use old pixels.
    fn update(&self, timeout_ms: u32) -> Result<bool, String> {
        let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
        let mut resource = None;
        match unsafe {
            self.desktop
                .AcquireNextFrame(timeout_ms, &mut info, &mut resource)
        } {
            Ok(()) => {}
            Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
            Err(e) => return Err(format!("AcquireNextFrame: {e}")),
        }
        // Always release a successful acquisition, even if the texture cast fails.
        let changed = info.LastPresentTime != 0;
        let copied = if changed {
            self.copy_region(resource)
        } else {
            Ok(())
        };
        unsafe { self.desktop.ReleaseFrame() }.map_err(|e| format!("ReleaseFrame: {e}"))?;
        copied.map(|()| changed)
    }

    fn copy_region(&self, resource: Option<IDXGIResource>) -> Result<(), String> {
        let texture: ID3D11Texture2D = resource
            .ok_or("Missing DXGI desktop resource")?
            .cast()
            .map_err(|e| format!("DXGI desktop texture: {e}"))?;
        // CopySubresourceRegion has no HRESULT. Never submit an incompatible box.
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { texture.GetDesc(&mut desc) };
        if (desc.Width, desc.Height) != self.screen_size
            || desc.Format != DXGI_FORMAT_B8G8R8A8_UNORM
            || desc.SampleDesc.Count != 1
        {
            return Err("DXGI desktop texture changed".into());
        }
        unsafe {
            self.context.CopySubresourceRegion(
                &self.staging,
                0,
                0,
                0,
                0,
                &texture,
                0,
                Some(&self.region),
            );
        }
        Ok(())
    }

    fn readback(&self, output: &mut RgbaImage) -> Result<(), String> {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.context
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
        }
        .map_err(|e| format!("Map (staging): {e}"))?;
        let _unmap = Unmap(self);
        let pitch = mapped.RowPitch as usize;
        let row_bytes = output.width() as usize * 4;
        if mapped.pData.is_null() || pitch < row_bytes {
            return Err("Invalid DXGI staging map".into());
        }
        let len = pitch
            .checked_mul(output.height() as usize - 1)
            .and_then(|n| n.checked_add(row_bytes))
            .filter(|&n| n <= isize::MAX as usize)
            .ok_or("Invalid DXGI readback length")?;
        // SAFETY: Map synchronizes the copy and the guard keeps the region mapped.
        // Only span through the last pixel, not padding after the final row.
        let bytes = unsafe { slice::from_raw_parts(mapped.pData.cast::<u8>(), len) };
        super::copy_bgra(bytes, pitch, output);
        Ok(())
    }
}

struct Unmap<'a>(&'a Duplication);

impl Drop for Unmap<'_> {
    fn drop(&mut self) {
        unsafe { self.0.context.Unmap(&self.0.staging, 0) };
    }
}
