//! A probe can recommend a route, never a COM object or an adapter ordinal.
use super::{mf, Api};
use ::windows::{
    core::{Interface, GUID},
    Win32::{
        Foundation::LUID,
        Graphics::{
            Direct3D11::{ID3D11Device, ID3D11Multithread},
            Dxgi::{
                IDXGIAdapter1, IDXGIFactory6, DXGI_ADAPTER_FLAG_SOFTWARE,
                DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
            },
        },
    },
};

// Newer than windows 0.61.3 (mfreadwrite.h, Windows 11 25H2). Older writers
// may ignore it, so still inspect the actual encoder after type negotiation.
const MF_READWRITE_USE_ONLY_HARDWARE_TRANSFORMS: GUID =
    GUID::from_u128(0xf9074427_bf8b_4f69_bbaf_524969056fb6);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Backend {
    D3d11(LUID),
    Automatic,
    Software,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Route {
    pub(super) backend: Backend,
    pub(super) tuned: bool,
}

pub(super) struct Adapters(Vec<(LUID, IDXGIAdapter1)>);

impl Adapters {
    pub(super) fn enumerate(api: &Api) -> Self {
        let Some(factory) = api.graphics.as_ref().and_then(|g| g.factory().ok()) else {
            return Self(Vec::new());
        };
        let mut adapters = Self(Vec::new());
        // On hybrid systems adapter zero may drive the monitor but lack a
        // suitable encoder. Try discrete GPUs first, then every other GPU.
        if let Ok(preferred) = factory.cast::<IDXGIFactory6>() {
            adapters.collect(|index| unsafe {
                preferred.EnumAdapterByGpuPreference(index, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE)
            });
        }
        adapters.collect(|index| unsafe { factory.EnumAdapters1(index) });
        adapters
    }

    fn collect(&mut self, get: impl Fn(u32) -> ::windows::core::Result<IDXGIAdapter1>) {
        for index in 0.. {
            let Ok(adapter) = get(index) else { break };
            let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
                continue;
            };
            if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
                && !self.0.iter().any(|(id, _)| *id == desc.AdapterLuid)
            {
                self.0.push((desc.AdapterLuid, adapter));
            }
        }
    }

    pub(super) fn routes(&self, hint: Option<Route>) -> Vec<Route> {
        let mut routes = Vec::new();
        // A driver can reject optional controls, including on the second input.
        // Exhaust hardware routes before requesting the software encoder.
        for tuned in [true, false] {
            for &(id, _) in &self.0 {
                routes.push(Route {
                    backend: Backend::D3d11(id),
                    tuned,
                });
            }
        }
        // Some MFTs take CPU samples only without a manager. Keep this path
        // distinct from explicit software, including in the probe hint.
        for backend in [Backend::Automatic, Backend::Software] {
            for tuned in [true, false] {
                routes.push(Route { backend, tuned });
            }
        }
        if let Some(index) = routes.iter().position(|route| Some(*route) == hint) {
            routes[..=index].rotate_right(1);
        }
        routes
    }

    pub(super) fn configure(
        &self,
        api: &Api,
        route: Route,
        attributes: &mf::IMFAttributes,
    ) -> Result<Option<VideoDevice>, String> {
        unsafe {
            attributes.SetUINT32(
                &mf::MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS,
                (route.backend != Backend::Software) as u32,
            )
        }
        .map_err(|e| format!("Configure H.264 acceleration: {e}"))?;

        let Backend::D3d11(id) = route.backend else {
            return Ok(None);
        };
        let graphics = api.graphics.as_ref().ok_or("D3D11 unavailable")?;
        let (_, adapter) = self
            .0
            .iter()
            .find(|(key, _)| *key == id)
            .ok_or("GPU unavailable")?;
        let device = graphics
            .device(adapter)
            .map_err(|e| format!("D3D11CreateDevice: {e}"))?;
        // The writer and async hardware MFT may share the immediate context
        // across MF work queues even though we submit system-memory NV12.
        unsafe {
            let lock = device
                .GetImmediateContext()
                .and_then(|context| context.cast::<ID3D11Multithread>())
                .or_else(|_| device.cast::<ID3D11Multithread>())
                .map_err(|e| format!("D3D11 multithread protection: {e}"))?;
            let _ = lock.SetMultithreadProtected(true); // Returns the previous state.
            let manager = graphics
                .manager(&device)
                .map_err(|e| format!("DXGI device manager: {e}"))?;
            attributes
                .SetUnknown(&mf::MF_SINK_WRITER_D3D_MANAGER, &manager)
                .map_err(|e| format!("Attach DXGI device manager: {e}"))?;
            // A hardware MFT can support CPU buffers but not D3D surfaces. Let
            // the writer negotiate that input without relaxing the MFT check.
            attributes
                .SetUINT32(&mf::MF_READWRITE_D3D_OPTIONAL, 1)
                .map_err(|e| format!("Allow system-memory NV12: {e}"))?;
            if route.tuned {
                attributes
                    .SetUINT32(&MF_READWRITE_USE_ONLY_HARDWARE_TRANSFORMS, 1)
                    .map_err(|e| format!("Require hardware MFT: {e}"))?;
            }
            Ok(Some(VideoDevice {
                _manager: manager,
                _device: device,
            }))
        }
    }
}

// Release the writer first, then its manager and finally the D3D11 device.
pub(super) struct VideoDevice {
    _manager: mf::IMFDXGIDeviceManager,
    _device: ID3D11Device,
}
