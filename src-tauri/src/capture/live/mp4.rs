//! Native H.264 encoders never leave their owning thread. No video bytes go
//! through IPC, including during the capability check.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use self::linux::Encoder;
#[cfg(target_os = "macos")]
use self::macos::Encoder;
#[cfg(windows)]
use self::windows::Encoder;

use super::{err, options::Config, recording::MAX_BYTES};
use image::{Rgba, RgbaImage};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    time::Duration,
};
use tempfile::TempDir;

const NAME: &str = "video.mp4";

pub(super) struct Mp4 {
    // Release the writer (including native handles) before removing its files.
    encoder: Encoder,
    dir: TempDir,
    pending: Option<(RgbaImage, Duration)>,
    period: Duration,
    check_size_at: Duration,
}

impl Mp4 {
    pub(super) fn open(config: &Config) -> Result<Self, String> {
        let mut builder = tempfile::Builder::new();
        builder.prefix("ipaste-rec-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(std::fs::Permissions::from_mode(0o700));
        }
        let dir = builder.tempdir().map_err(err)?;
        let encoder = Encoder::open(
            &dir.path().join(NAME),
            config.width,
            config.height,
            config.fps,
            config.bitrate(),
        )?;
        Ok(Self {
            encoder,
            dir,
            pending: None,
            period: Duration::from_secs_f64(1.0 / f64::from(config.fps)),
            check_size_at: Duration::from_secs(1),
        })
    }

    pub(super) fn push(
        &mut self,
        image: RgbaImage,
        at: Duration,
    ) -> Result<(bool, Option<RgbaImage>), String> {
        // A single pending frame accounts for a late capture without inventing
        // duplicate samples. Paused wall time is excluded by the recording clock.
        let spare = if let Some((last, start)) = self.pending.take() {
            let length = at.saturating_sub(start).max(Duration::from_micros(1));
            self.encoder.push(&last, start, length)?;
            // The platform has copied/converted this image. It is now safe for
            // the capture or resize stage to write the next frame into it.
            Some(last)
        } else {
            None
        };
        self.pending = Some((image, at));
        if at < self.check_size_at {
            return Ok((false, spare));
        }
        self.check_size_at = at + Duration::from_secs(1);
        let limited = self
            .dir
            .path()
            .join(NAME)
            .metadata()
            .is_ok_and(|m| m.len() >= MAX_BYTES);
        Ok((limited, spare))
    }

    pub(super) fn finish(mut self, elapsed: Duration) -> Result<(File, TempDir), String> {
        let (last, at) = self.pending.take().ok_or("empty")?;
        let duration = elapsed.saturating_sub(at).max(Duration::from_micros(1));
        let duration = if at.is_zero() {
            duration.max(self.period)
        } else {
            duration
        };
        self.encoder.push(&last, at, duration)?;
        self.encoder.finish()?;
        let file = File::open(self.dir.path().join(NAME)).map_err(err)?;
        if file.metadata().map_err(err)?.len() == 0 {
            return Err("empty".into());
        }
        Ok((file, self.dir))
    }
}

pub(super) fn probe(config: &Config) -> Result<(), String> {
    // Opening a codec alone is insufficient: drivers/plugins can fail on the
    // first input or while muxing. Use synthetic pixels, never the desktop.
    let mut writer = Mp4::open(config)?;
    let frame = RgbaImage::from_pixel(config.width, config.height, Rgba([0, 0, 0, 255]));
    let period = writer.period;
    writer.encoder.push(&frame, Duration::ZERO, period)?;
    writer.push(frame, period)?;
    let (mut file, dir) = writer.finish(period * 2)?;
    let valid = has_movie(&mut file).map_err(err)?;
    drop(file);
    dir.close().map_err(err)?;
    valid.then_some(()).ok_or_else(|| "encoder".into())
}

// A muxer can successfully close a header-only file after a device drops the
// first samples. Reject that result without loading the whole clip into RAM.
fn has_movie(file: &mut File) -> std::io::Result<bool> {
    let total = file.metadata()?.len();
    let mut offset = 0;
    let (mut index, mut media) = (false, false);
    while total.saturating_sub(offset) >= 8 {
        file.seek(SeekFrom::Start(offset))?;
        let mut header = [0; 8];
        file.read_exact(&mut header)?;
        let length = u32::from_be_bytes(header[..4].try_into().unwrap());
        let (length, prefix) = match length {
            0 => (total - offset, 8),
            1 => {
                let mut extended = [0; 8];
                file.read_exact(&mut extended)?;
                (u64::from_be_bytes(extended), 16)
            }
            n => (u64::from(n), 8),
        };
        if length < prefix || length > total - offset {
            break;
        }
        if length > prefix {
            index |= &header[4..] == b"moov";
            media |= &header[4..] == b"mdat";
        }
        if index && media {
            return Ok(true);
        }
        offset += length;
    }
    Ok(false)
}
