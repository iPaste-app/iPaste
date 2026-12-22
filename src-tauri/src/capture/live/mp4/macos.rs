//! The recording worker owns the only reference to the native writer.
use image::RgbaImage;
use objc2::{
    rc::{autoreleasepool, Retained},
    runtime::AnyObject,
};
use objc2_foundation::NSString;
use std::{
    ffi::{c_char, CString},
    os::unix::ffi::OsStrExt,
    path::Path,
    ptr,
    time::Duration,
};

#[link(name = "AVFoundation", kind = "framework")]
#[link(name = "Accelerate", kind = "framework")]
#[link(name = "CoreFoundation", kind = "framework")]
#[link(name = "CoreMedia", kind = "framework")]
#[link(name = "CoreVideo", kind = "framework")]
#[link(name = "Foundation", kind = "framework")]
#[link(name = "VideoToolbox", kind = "framework")]
unsafe extern "C" {
    fn ipaste_mp4_open(
        path: *const c_char,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
        out: *mut *mut AnyObject,
    ) -> *const NSString;
    fn ipaste_mp4_push(
        writer: *const AnyObject,
        rgba: *const u8,
        width: u32,
        height: u32,
        start_us: i64,
        end_us: i64,
    ) -> *const NSString;
    fn ipaste_mp4_finish(writer: *const AnyObject) -> *const NSString;
}

// The helper returns nil or a borrowed error string. Drain per frame, not just
// at thread exit, and copy the diagnostic before its pool goes away.
unsafe fn call(operation: impl FnOnce() -> *const NSString) -> Result<(), String> {
    autoreleasepool(|_| match unsafe { operation().as_ref() } {
        Some(error) => Err(error.to_string()),
        None => Ok(()),
    })
}

// Retained<AnyObject> is thread-affine. Releasing an unfinished writer cancels it.
pub(super) struct Encoder(Retained<AnyObject>);

impl Encoder {
    pub(super) fn open(
        path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
    ) -> Result<Self, String> {
        if width == 0 || height == 0 || (width | height) & 1 != 0 {
            return Err("H.264 requires positive even dimensions".into());
        }
        if fps == 0 || bitrate == 0 {
            return Err("H.264 frame rate and bitrate must be positive".into());
        }
        let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| "Invalid MP4 path")?;
        let mut writer = ptr::null_mut();
        // SAFETY: The path is borrowed synchronously. On success open transfers
        // exactly one retained IPasteMP4Encoder to the caller.
        unsafe {
            call(|| ipaste_mp4_open(path.as_ptr(), width, height, fps, bitrate, &mut writer))?;
            Retained::from_raw(writer)
                .map(Self)
                .ok_or_else(|| "Missing AVFoundation writer".into())
        }
    }

    pub(super) fn push(
        &mut self,
        image: &RgbaImage,
        at: Duration,
        duration: Duration,
    ) -> Result<(), String> {
        // Round absolute endpoints on the MP4 clock so adjacent samples share
        // a boundary even at frame rates that don't divide one million.
        let ticks = |ns: u128| i64::try_from((ns + 500) / 1_000).map_err(|_| "MP4 time overflow");
        let start = ticks(at.as_nanos())?;
        let end = ticks(at.as_nanos() + duration.as_nanos())?;
        if !(1..=i64::from(u32::MAX)).contains(&(end - start)) {
            return Err("MP4 sample duration is out of range".into());
        }
        let (width, height) = image.dimensions();
        // SAFETY: The helper verifies the dimensions against the pool buffer
        // and copies the packed RGBA pixels before returning to Rust.
        unsafe {
            call(|| {
                ipaste_mp4_push(
                    Retained::as_ptr(&self.0),
                    image.as_raw().as_ptr(),
                    width,
                    height,
                    start,
                    end,
                )
            })
        }
    }

    pub(super) fn finish(self) -> Result<(), String> {
        // SAFETY: The writer remains retained until the synchronous call returns.
        unsafe { call(|| ipaste_mp4_finish(Retained::as_ptr(&self.0))) }
    }
}
