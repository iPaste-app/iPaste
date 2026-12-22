//! Negotiate static options before the writer sets the MFT media types. Apply
//! the optional, typed real-time controls to the selected encoder before start.
use super::{
    mf,
    route::{Backend, Route},
    Api, Settings,
};
use ::windows::{
    core::{Interface, Result as WinResult, GUID},
    Win32::System::Variant::VARIANT,
};

pub(super) fn parameters(api: &Api, settings: &Settings) -> WinResult<mf::IMFAttributes> {
    let (width, height) = settings.layout.size;
    let pixels_per_second = u64::from(width) * u64::from(height) * u64::from(settings.fps);
    let high_load = pixels_per_second >= 1920 * 1080 * 60;
    let options = api.attributes(4)?;
    unsafe {
        // 0 is fastest. Stay in the low-complexity band even for smaller clips.
        options.SetUINT32(
            &mf::CODECAPI_AVEncCommonQualityVsSpeed,
            if high_load { 0 } else { 33 },
        )?;
        options.SetUINT32(&mf::CODECAPI_AVEncMPVDefaultBPictureCount, 0)?;
        if high_load {
            // Single-pass CBR with the requested bit budget, not a quality mode
            // which can ignore the average bitrate or need extra lookahead.
            options.SetUINT32(
                &mf::CODECAPI_AVEncCommonRateControlMode,
                mf::eAVEncCommonRateControlMode_CBR.0 as u32,
            )?;
            options.SetUINT32(&mf::CODECAPI_AVEncCommonMeanBitRate, settings.bitrate)?;
        }
    }
    Ok(options)
}

pub(super) fn configure(
    writer: &mf::IMFSinkWriter,
    stream: u32,
    route: Route,
) -> Result<(), String> {
    if route.backend == Backend::Software && !route.tuned {
        return Ok(());
    }
    let encoder = selected_encoder(writer, stream);
    // ENABLE_HARDWARE_TRANSFORMS alone silently accepts a software MFT. The
    // hardware URL belongs to the *encoder*, not a converter or the DXGI device.
    let hardware = encoder.as_ref().and_then(hardware_mft);
    match route.backend {
        Backend::D3d11(_) if hardware != Some(true) => {
            return Err("No confirmed hardware H.264 MFT on this adapter".into());
        }
        Backend::Automatic if hardware == Some(false) => {
            return Err("Automatic H.264 selection resolved to software".into());
        }
        _ => {}
    }
    if route.tuned {
        if let Some(codec) = encoder.and_then(|mft| mft.cast::<mf::ICodecAPI>().ok()) {
            // VT_BOOL is different from IMFAttributes' UINT32 representation.
            // Unsupported or read-only hints must not rule out an otherwise usable MFT.
            let enabled = VARIANT::from(true);
            unsafe {
                let _ = codec.SetValue(&mf::CODECAPI_AVEncCommonRealTime, &enabled);
                let _ = codec.SetValue(&mf::CODECAPI_AVLowLatencyMode, &enabled);
            }
        }
    }
    Ok(())
}

fn hardware_mft(encoder: &mf::IMFTransform) -> Option<bool> {
    let attributes = unsafe { encoder.GetAttributes() }.ok()?;
    match unsafe { attributes.GetItem(&mf::MFT_ENUM_HARDWARE_URL_Attribute, None) } {
        Ok(()) => Some(true),
        Err(e) if e.code() == mf::MF_E_ATTRIBUTENOTFOUND => Some(false),
        Err(_) => None,
    }
}

fn selected_encoder(writer: &mf::IMFSinkWriter, stream: u32) -> Option<mf::IMFTransform> {
    if let Ok(extended) = writer.cast::<mf::IMFSinkWriterEx>() {
        for index in 0.. {
            let mut category = GUID::zeroed();
            let mut transform = None;
            let result = unsafe {
                extended.GetTransformForStream(stream, index, Some(&mut category), &mut transform)
            };
            if result.is_err() || transform.is_none() {
                break;
            }
            if category == mf::MFT_CATEGORY_VIDEO_ENCODER {
                return transform;
            }
        }
    }
    // With a stream index (not MEDIASINK) and GUID_NULL this queries the encoder.
    let mut raw = std::ptr::null_mut();
    unsafe {
        writer
            .GetServiceForStream(stream, &GUID::zeroed(), &mf::IMFTransform::IID, &mut raw)
            .ok()?;
        (!raw.is_null()).then(|| mf::IMFTransform::from_raw(raw))
    }
}
