//! The live session holds only a control channel or a completed file. The
//! thread-affine encoders themselves stay on the native recording worker.
use super::{
    animation::Animation,
    avi::Avi,
    err,
    mp4::Mp4,
    options::{Config, Format, Quality},
    recorder::Worker,
};
use image::RgbaImage;
use std::{
    fs::File,
    io::{self, Seek},
    path::Path,
    time::Duration,
};
use tempfile::TempDir;

// Leave room for the last frame and index below the AVI 1.0 2 GiB limit.
pub(super) const MAX_BYTES: u64 = 1_900_000_000;

pub(super) enum Writer {
    Avi(Avi),
    Mp4(Box<Mp4>),
    Gif {
        animation: Option<Box<Animation>>,
        speed: i32,
    },
}

impl Writer {
    pub(super) fn open(config: &Config) -> Result<Self, String> {
        let quality = config.quality;
        match config.format {
            Format::Mp4 => Mp4::open(config).map(Box::new).map(Self::Mp4),
            Format::Avi => {
                let jpeg = match quality {
                    Quality::Low => 62,
                    Quality::Standard => 78,
                    Quality::High => 88,
                    Quality::Ultra => 96,
                };
                let file = tempfile::tempfile().map_err(err)?;
                Avi::new(file, config.width, config.height, config.fps, jpeg)
                    .map(Self::Avi)
                    .map_err(err)
            }
            Format::Gif => Ok(Self::Gif {
                animation: None,
                speed: match quality {
                    Quality::Low => 30,
                    Quality::Standard => 15,
                    Quality::High | Quality::Ultra => 4,
                },
            }),
        }
    }

    pub(super) fn push(
        &mut self,
        image: RgbaImage,
        at: Duration,
    ) -> Result<(bool, Option<RgbaImage>), String> {
        match self {
            Self::Avi(avi) => avi.push(image, at).map(|full| (full, None)),
            Self::Mp4(mp4) => mp4.push(image, at),
            Self::Gif { animation, speed } => {
                if let Some(gif) = animation {
                    return gif.push(image, at).map(|full| (full, None));
                }
                let file = tempfile::tempfile().map_err(err)?;
                *animation = Some(Box::new(Animation::new(file, image, *speed)?));
                Ok((false, None))
            }
        }
    }

    pub(super) fn finish(self, elapsed: Duration) -> Result<Completed, String> {
        let (file, dir, format) = match self {
            Self::Avi(avi) => (avi.finish(elapsed).map_err(err)?, None, Format::Avi),
            Self::Gif { animation, .. } => (
                animation.ok_or("empty")?.finish(elapsed)?,
                None,
                Format::Gif,
            ),
            Self::Mp4(mp4) => {
                let (file, dir) = mp4.finish(elapsed)?;
                (file, Some(dir), Format::Mp4)
            }
        };
        Ok(Completed {
            file,
            _dir: dir,
            format,
        })
    }
}

#[derive(Default)]
pub(super) enum Recording {
    #[default]
    Empty,
    Running(Worker),
    Ready(Completed),
}

pub(super) struct Completed {
    // The file must close first, especially on Windows.
    file: File,
    _dir: Option<TempDir>,
    pub(super) format: Format,
}

impl Completed {
    pub(super) fn save(&mut self, path: &Path) -> Result<(), String> {
        let ext = self.format.extension();
        if path
            .extension()
            .is_some_and(|e| !e.eq_ignore_ascii_case(std::ffi::OsStr::new(ext)))
        {
            return Err("extension".into());
        }
        let parent = path.parent().ok_or("Invalid destination")?;
        let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(err)?;
        self.file.rewind().map_err(err)?;
        io::copy(&mut self.file, &mut temp).map_err(err)?;
        temp.as_file().sync_all().map_err(err)?;
        // Only overwrite a path explicitly confirmed by the system save dialog.
        if path.extension().is_some() {
            temp.persist(path).map_err(err)?;
        } else {
            temp.persist_noclobber(path.with_extension(ext))
                .map_err(err)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    #[test]
    fn gif_coalesces_identical_frames_and_can_be_saved_again() {
        let mut writer = Writer::Gif {
            animation: None,
            speed: 15,
        };
        for (ms, red) in [(0, 0), (100, 0), (310, 255)] {
            let frame = RgbaImage::from_pixel(720, 40, Rgba([red, 0, 0, 255]));
            writer.push(frame, Duration::from_millis(ms)).unwrap();
        }
        let mut clip = writer.finish(Duration::from_millis(450)).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clip");
        clip.save(&path).unwrap();
        assert!(clip.save(&path).is_err());
        assert!(clip.save(&path.with_extension("mp4")).is_err());
        let path = path.with_extension("gif");
        clip.save(&path).unwrap();
        let mut reader = gif::DecodeOptions::new()
            .read_info(File::open(path).unwrap())
            .unwrap();
        assert_eq!(reader.width(), 720);
        assert_eq!(reader.repeat(), gif::Repeat::Infinite);
        assert_eq!(reader.read_next_frame().unwrap().unwrap().delay, 31);
        assert_eq!(reader.read_next_frame().unwrap().unwrap().delay, 14);
        assert!(reader.read_next_frame().unwrap().is_none());
    }
}
