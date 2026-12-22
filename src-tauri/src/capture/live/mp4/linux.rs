//! Runtime-only GStreamer H.264/MP4 backend. All handles stay on the recording worker.
mod codecs;
mod ffi;
mod pipeline;

use codecs::{Factory, Settings};
use ffi::Api;
use image::RgbaImage;
use pipeline::{Frame, Pipeline};
use std::{
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::Seek,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const PUSH_TIMEOUT: Duration = Duration::from_secs(2);
const FINISH_TIMEOUT: Duration = Duration::from_secs(8);
const STARTUP_FRAMES: usize = 2;

pub(super) struct Encoder {
    api: &'static Api,
    settings: Settings,
    file: File,
    unfinished: Option<PathBuf>,
    pipeline: Option<(Factory, Pipeline)>,
    choices: VecDeque<(Factory, String)>,
    startup: Vec<Frame>,
    frames: usize,
}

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
        let api = Api::get()?;
        // A regular, seekable fd lets the muxer patch the mdat header. fdsink
        // borrows it; even a non-UTF-8 path never enters the pipeline string.
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| e.to_string())?;
        let settings = Settings {
            size: (width, height),
            fps,
            bitrate,
        };
        let choices = settings.pipelines(api, &file);
        let mut encoder = Self {
            api,
            settings,
            file,
            unfinished: Some(path.to_owned()),
            pipeline: None,
            choices,
            startup: Vec::new(),
            frames: 0,
        };
        encoder.with_pipeline(PUSH_TIMEOUT, |_, _| Ok(()))?;
        Ok(encoder)
    }

    // A registered factory may still fail on device access, negotiation or EOS.
    // All attempts share a deadline. Never rebuild once any input is unavailable.
    fn with_pipeline(
        &mut self,
        timeout: Duration,
        operation: impl Fn(&Pipeline, Instant) -> Result<(), String>,
    ) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        // Reserve time for a replacement if a device accepts data but stalls.
        let first_deadline = if self.choices.is_empty() {
            deadline
        } else {
            deadline - timeout / 2
        };
        let mut error = match &self.pipeline {
            Some((factory, pipe)) => match operation(pipe, first_deadline) {
                Ok(()) => return Ok(()),
                Err(error) => format!("{}: {error}", factory.to_string_lossy()),
            },
            None => "No GStreamer H.264 encoder available (x264enc or openh264enc)".into(),
        };
        self.pipeline = None;
        while let Some((factory, description)) = self.choices.pop_front() {
            if Instant::now() >= deadline {
                break;
            }
            self.file.set_len(0).map_err(|e| e.to_string())?;
            self.file.rewind().map_err(|e| e.to_string())?;
            let attempt = Pipeline::start(self.api, &description).and_then(|pipe| {
                for frame in &self.startup {
                    pipe.push(frame, deadline)?;
                }
                operation(&pipe, deadline)?;
                Ok(pipe)
            });
            match attempt {
                Ok(pipe) => {
                    self.pipeline = Some((factory, pipe));
                    return Ok(());
                }
                Err(reason) => error = format!("{}: {reason}", factory.to_string_lossy()),
            }
        }
        Err(error)
    }

    pub(super) fn push(
        &mut self,
        image: &RgbaImage,
        at: Duration,
        duration: Duration,
    ) -> Result<(), String> {
        if image.dimensions() != self.settings.size {
            return Err("MP4 frame dimensions changed".into());
        }
        let frame = Frame::new(self.api, image.as_raw(), at, duration)?;
        self.with_pipeline(PUSH_TIMEOUT, |pipe, deadline| pipe.push(&frame, deadline))?;
        self.frames += 1;
        // Keep refs (not additional pixel copies) through the two-frame probe.
        // Once committed, surface late failures instead of losing earlier video.
        if self.frames <= STARTUP_FRAMES && !self.choices.is_empty() {
            self.startup.push(frame);
        } else if !self.startup.is_empty() {
            self.startup.clear();
            self.choices.clear();
        }
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<(), String> {
        if self.frames == 0 {
            return Err("Empty MP4 recording".into());
        }
        self.with_pipeline(FINISH_TIMEOUT, Pipeline::finish)?;
        if self.frames <= STARTUP_FRAMES {
            if let Some((factory, _)) = &self.pipeline {
                self.settings.remember(*factory);
            }
        }
        self.unfinished = None;
        Ok(())
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        self.pipeline = None;
        if let Some(path) = &self.unfinished {
            let _ = fs::remove_file(path);
        }
    }
}
