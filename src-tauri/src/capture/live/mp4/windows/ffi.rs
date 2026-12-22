//! Keep optional Media Foundation and D3D factories out of the import table.
//! The windows crate still supplies the COM vtables, constants and ABI types.
use super::mf;
use ::windows::{
    core::{Interface, Result as WinResult, GUID, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::{E_POINTER, HMODULE},
        Graphics::{
            Direct3D::{D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL},
            Direct3D11::{
                ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_FLAG,
                D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION,
            },
            Dxgi::{IDXGIAdapter1, IDXGIFactory1},
        },
    },
};
use std::{
    ffi::{c_void, CStr},
    io, ptr,
};
use windows_sys::Win32::{
    Foundation::{FreeLibrary, HMODULE as RawModule},
    System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
};

type Proc = unsafe extern "system" fn() -> isize;
type Out = *mut *mut c_void;

struct Module(RawModule);

impl Module {
    fn load(name: &str) -> Result<Self, String> {
        let wide = HSTRING::from(name);
        let handle =
            unsafe { LoadLibraryExW(wide.as_ptr(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        if handle.is_null() {
            return Err(format!(
                "LoadLibraryExW({name}): {}",
                io::Error::last_os_error()
            ));
        }
        Ok(Self(handle))
    }

    fn address(&self, name: &CStr) -> Result<Proc, String> {
        unsafe { GetProcAddress(self.0, name.as_ptr().cast()) }
            .ok_or_else(|| format!("GetProcAddress({name:?}): {}", io::Error::last_os_error()))
    }
}

impl Drop for Module {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0) };
    }
}

// Raw signatures from windows 0.61.3's windows_link declarations, not the
// projected Rust wrappers. Keep all module references until COM teardown.
macro_rules! bind {
    ($module:ident, $symbol:literal) => {{
        let address = $module.address($symbol)?;
        // SAFETY: each field below has the ABI of the named system export.
        unsafe { std::mem::transmute::<Proc, _>(address) }
    }};
}

pub(super) struct Api {
    startup: unsafe extern "system" fn(u32, u32) -> HRESULT,
    shutdown: unsafe extern "system" fn() -> HRESULT,
    stride: unsafe extern "system" fn(u32, u32, *mut i32) -> HRESULT,
    buffer: unsafe extern "system" fn(u32, u32, Out) -> HRESULT,
    media_type: unsafe extern "system" fn(Out) -> HRESULT,
    attributes: unsafe extern "system" fn(Out, u32) -> HRESULT,
    sample: unsafe extern "system" fn(Out) -> HRESULT,
    file: unsafe extern "system" fn(
        mf::MF_FILE_ACCESSMODE,
        mf::MF_FILE_OPENMODE,
        mf::MF_FILE_FLAGS,
        PCWSTR,
        Out,
    ) -> HRESULT,
    writer: unsafe extern "system" fn(PCWSTR, *mut c_void, *mut c_void, Out) -> HRESULT,
    _readwrite: Module,
    _platform: Module,
    pub(super) graphics: Option<Graphics>,
}

impl Api {
    pub(super) fn load() -> Result<Self, String> {
        let platform = Module::load("mfplat.dll")?;
        let readwrite = Module::load("mfreadwrite.dll")?;
        // Resolve everything before MFStartup, including its matching shutdown.
        Ok(Self {
            startup: bind!(platform, c"MFStartup"),
            shutdown: bind!(platform, c"MFShutdown"),
            stride: bind!(platform, c"MFGetStrideForBitmapInfoHeader"),
            buffer: bind!(platform, c"MFCreateAlignedMemoryBuffer"),
            media_type: bind!(platform, c"MFCreateMediaType"),
            attributes: bind!(platform, c"MFCreateAttributes"),
            sample: bind!(platform, c"MFCreateSample"),
            file: bind!(platform, c"MFCreateFile"),
            writer: bind!(readwrite, c"MFCreateSinkWriterFromURL"),
            // A missing graphics DLL/export must not disable software encoding.
            graphics: Graphics::load(&platform).ok(),
            _readwrite: readwrite,
            _platform: platform,
        })
    }

    pub(super) fn startup(&self) -> WinResult<()> {
        unsafe { (self.startup)(mf::MF_VERSION, mf::MFSTARTUP_FULL) }.ok()
    }

    pub(super) fn shutdown(&self) {
        let _ = unsafe { (self.shutdown)() };
    }

    pub(super) fn nv12_stride(&self, width: u32) -> WinResult<i32> {
        let mut stride = 0;
        unsafe { (self.stride)(mf::MFVideoFormat_NV12.data1, width, &mut stride) }.ok()?;
        Ok(stride)
    }

    pub(super) fn buffer(&self, bytes: u32) -> WinResult<mf::IMFMediaBuffer> {
        unsafe { create(|out| (self.buffer)(bytes, mf::MF_32_BYTE_ALIGNMENT, out)) }
    }

    pub(super) fn media_type(&self) -> WinResult<mf::IMFMediaType> {
        unsafe { create(|out| (self.media_type)(out)) }
    }

    pub(super) fn attributes(&self, capacity: u32) -> WinResult<mf::IMFAttributes> {
        unsafe { create(|out| (self.attributes)(out, capacity)) }
    }

    pub(super) fn sample(&self) -> WinResult<mf::IMFSample> {
        unsafe { create(|out| (self.sample)(out)) }
    }

    pub(super) fn create_file(&self, name: &HSTRING) -> WinResult<mf::IMFByteStream> {
        unsafe {
            create(|out| {
                (self.file)(
                    mf::MF_ACCESSMODE_READWRITE,
                    mf::MF_OPENMODE_FAIL_IF_EXIST,
                    mf::MF_FILEFLAGS_NONE,
                    PCWSTR(name.as_ptr()),
                    out,
                )
            })
        }
    }

    pub(super) fn writer(
        &self,
        file: &mf::IMFByteStream,
        attributes: &mf::IMFAttributes,
    ) -> WinResult<mf::IMFSinkWriter> {
        // Both input references are borrowed; the writer retains its own as needed.
        unsafe {
            create(|out| (self.writer)(PCWSTR::null(), file.as_raw(), attributes.as_raw(), out))
        }
    }
}

pub(super) struct Graphics {
    factory: unsafe extern "system" fn(*const GUID, Out) -> HRESULT,
    device: unsafe extern "system" fn(
        *mut c_void,
        D3D_DRIVER_TYPE,
        HMODULE,
        D3D11_CREATE_DEVICE_FLAG,
        *const D3D_FEATURE_LEVEL,
        u32,
        u32,
        Out,
        *mut D3D_FEATURE_LEVEL,
        Out,
    ) -> HRESULT,
    manager: unsafe extern "system" fn(*mut u32, Out) -> HRESULT,
    _d3d11: Module,
    _dxgi: Module,
}

impl Graphics {
    fn load(platform: &Module) -> Result<Self, String> {
        let dxgi = Module::load("dxgi.dll")?;
        let d3d11 = Module::load("d3d11.dll")?;
        Ok(Self {
            factory: bind!(dxgi, c"CreateDXGIFactory1"),
            device: bind!(d3d11, c"D3D11CreateDevice"),
            manager: bind!(platform, c"MFCreateDXGIDeviceManager"),
            _d3d11: d3d11,
            _dxgi: dxgi,
        })
    }

    pub(super) fn factory(&self) -> WinResult<IDXGIFactory1> {
        unsafe { create(|out| (self.factory)(&IDXGIFactory1::IID, out)) }
    }

    pub(super) fn device(&self, adapter: &IDXGIAdapter1) -> WinResult<ID3D11Device> {
        // An explicit IDXGIAdapter requires UNKNOWN, not HARDWARE or WARP.
        unsafe {
            create(|out| {
                (self.device)(
                    adapter.as_raw(),
                    D3D_DRIVER_TYPE_UNKNOWN,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    ptr::null(),
                    0,
                    D3D11_SDK_VERSION,
                    out,
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            })
        }
    }

    pub(super) fn manager(&self, device: &ID3D11Device) -> WinResult<mf::IMFDXGIDeviceManager> {
        let mut token = 0;
        unsafe {
            let manager: mf::IMFDXGIDeviceManager = create(|out| (self.manager)(&mut token, out))?;
            manager.ResetDevice(device, token)?;
            Ok(manager)
        }
    }
}

// SAFETY: the selected factory must return one owned reference of exactly T on
// success. Never adopt an unspecified output on failure or AddRef it a second time.
unsafe fn create<T: Interface>(factory: impl FnOnce(Out) -> HRESULT) -> WinResult<T> {
    let mut raw = ptr::null_mut();
    factory(&mut raw).ok()?;
    if raw.is_null() {
        return Err(E_POINTER.into());
    }
    Ok(unsafe { T::from_raw(raw) })
}
