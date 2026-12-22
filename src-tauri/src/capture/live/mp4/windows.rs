//! Thread-affine Media Foundation encoder. The caller owns the recording clock.
mod codec;
mod ffi;
mod nv12;
mod route;
mod sink;

use ::windows::Win32::{
    Media::MediaFoundation as mf,
    System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
};
use ffi::Api;
use image::RgbaImage;
use route::{Adapters, Route};
use sink::Sink;
use std::{
    marker::PhantomData,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

struct Apartment(PhantomData<*mut ()>);

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

struct Runtime {
    // After MFShutdown, uninitialize COM before unloading the DLLs.
    _apartment: Apartment,
    api: Api,
}

impl Runtime {
    fn start() -> Result<Self, String> {
        let api = Api::load()?;
        // Both S_OK and S_FALSE need a matching CoUninitialize, even if MFStartup fails.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|e| format!("CoInitializeEx (MTA): {e}"))?;
        let apartment = Apartment(PhantomData);
        api.startup().map_err(|e| format!("MFStartup: {e}"))?;
        Ok(Self {
            _apartment: apartment,
            api,
        })
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        self.api.shutdown();
    }
}

struct Settings {
    path: PathBuf,
    layout: nv12::Layout,
    fps: u32,
    bitrate: u32,
}

// The probe and recording may run on different workers. Share only a one-shot
// preference, never a path, COM interface or frame from the probing thread.
type Profile = (u32, u32, u32, u32);
static RECENT_ROUTE: Mutex<Option<(Profile, Instant, Route)>> = Mutex::new(None);

impl Settings {
    fn profile(&self) -> Profile {
        let (width, height) = self.layout.size;
        (width, height, self.fps, self.bitrate)
    }

    fn take_hint(&self) -> Option<Route> {
        RECENT_ROUTE
            .lock()
            .ok()
            .and_then(|mut recent| recent.take_if(|(key, _, _)| *key == self.profile()))
            .filter(|(_, at, _)| at.elapsed() < Duration::from_secs(60))
            .map(|(_, _, route)| route)
    }

    fn remember(&self, route: Route) {
        if let Ok(mut recent) = RECENT_ROUTE.lock() {
            *recent = Some((self.profile(), Instant::now(), route));
        }
    }
}

struct Frame {
    buffer: mf::IMFMediaBuffer,
    time: i64,
    duration: i64,
}

// Some MFTs defer initialization errors until a later WriteSample or Finalize.
// Retain the two input buffers needed to replay the entire capability probe,
// but never restart a longer recording and silently lose its earlier frames.
const REPLAY_LIMIT: usize = 2;

struct Startup {
    adapters: Adapters,
    remaining: std::vec::IntoIter<Route>,
    frames: Vec<Frame>,
    failures: Vec<String>,
}

impl Startup {
    fn new(api: &Api, settings: &Settings) -> Self {
        let adapters = Adapters::enumerate(api);
        let remaining = adapters.routes(settings.take_hint()).into_iter();
        Self {
            adapters,
            remaining,
            frames: Vec::with_capacity(REPLAY_LIMIT),
            failures: Vec::new(),
        }
    }

    fn next(&mut self, api: &Api, settings: &Settings) -> Result<Sink, String> {
        for route in &mut self.remaining {
            let attempt = Sink::open(api, settings, &self.adapters, route).and_then(|mut sink| {
                for frame in &self.frames {
                    sink.write(api, frame)?;
                }
                Ok(sink)
            });
            match attempt {
                Ok(sink) => return Ok(sink),
                Err(error) => self.failures.push(format!("{route:?}: {error}")),
            }
        }
        let (width, height) = settings.layout.size;
        Err(format!(
            "H.264 {width}x{height} at {} fps, {} bit/s: {}",
            settings.fps,
            settings.bitrate,
            self.failures.join("; ")
        ))
    }
}

pub(super) struct Encoder {
    sink: Option<Sink>,
    startup: Option<Startup>,
    settings: Settings,
    // Fields drop in declaration order: release every MF interface before shutdown.
    runtime: Runtime,
}

impl Encoder {
    pub(super) fn open(
        path: &Path,
        width: u32,
        height: u32,
        fps: u32,
        bitrate: u32,
    ) -> Result<Self, String> {
        if fps == 0 || bitrate == 0 {
            return Err("H.264 frame rate and bitrate must be positive".into());
        }
        let runtime = Runtime::start()?;
        let api = &runtime.api;
        let settings = Settings {
            path: path.to_owned(),
            layout: nv12::Layout::new(api, width, height)?,
            fps,
            bitrate,
        };
        let mut startup = Startup::new(api, &settings);
        let sink = startup.next(api, &settings)?;
        Ok(Self {
            sink: Some(sink),
            startup: Some(startup),
            settings,
            runtime,
        })
    }

    fn with_sink(
        &mut self,
        op: impl Fn(&mut Sink, &Api) -> Result<(), String>,
    ) -> Result<(), String> {
        let api = &self.runtime.api;
        loop {
            let sink = self.sink.as_mut().ok_or("Inactive MP4 encoder")?;
            let Err(error) = op(sink, api) else {
                return Ok(());
            };
            let route = sink.route;
            // Release every reference to the old file before trying the next
            // route. Never start a replacement with just the tail of a movie.
            drop(self.sink.take());
            let Some(startup) = &mut self.startup else {
                return Err(format!("{route:?}: {error}"));
            };
            startup.failures.push(format!("{route:?}: {error}"));
            self.sink = Some(startup.next(api, &self.settings)?);
        }
    }

    pub(super) fn push(
        &mut self,
        image: &RgbaImage,
        at: Duration,
        duration: Duration,
    ) -> Result<(), String> {
        let (time, duration) = timestamps(at, duration)?;
        let frame = Frame {
            buffer: self.settings.layout.encode(&self.runtime.api, image)?,
            time,
            duration,
        };
        self.with_sink(|sink, api| sink.write(api, &frame))?;
        if let Some(startup) = &mut self.startup {
            if startup.frames.len() < REPLAY_LIMIT {
                startup.frames.push(frame);
            } else {
                self.startup = None;
            }
        }
        Ok(())
    }

    pub(super) fn finish(mut self) -> Result<(), String> {
        let retained = self.startup.as_ref().map(|startup| startup.frames.len());
        if retained == Some(0) {
            return Err("Cannot finalize an empty MP4".into());
        }
        self.with_sink(|sink, _| sink.finish(retained))?;
        // Finalize itself can switch routes. Cache only the one that produced
        // a complete two-frame movie, including the GPU LUID and option set.
        if let (Some(REPLAY_LIMIT), Some(sink)) = (retained, &self.sink) {
            self.settings.remember(sink.route);
        }
        Ok(())
    }
}

fn timestamps(at: Duration, duration: Duration) -> Result<(i64, i64), String> {
    // Round both ends to MF's 100 ns clock, not each duration independently.
    let ticks = |ns: u128| i64::try_from((ns + 50) / 100).map_err(|_| "MP4 timestamp overflow");
    let start = ticks(at.as_nanos())?;
    let end = ticks(at.as_nanos() + duration.as_nanos())?;
    if end <= start {
        return Err("MP4 frame duration must span at least one 100 ns tick".into());
    }
    Ok((start, end - start))
}

#[cfg(test)]
#[test]
fn adjacent_frames_share_the_same_tick_boundary() {
    let ns = Duration::from_nanos;
    let (a, da) = timestamps(ns(0), ns(33_333_333)).unwrap();
    let (b, db) = timestamps(ns(33_333_333), ns(33_333_334)).unwrap();
    let (c, dc) = timestamps(ns(66_666_667), ns(33_333_333)).unwrap();
    assert_eq!((a, a + da, b + db, c + dc), (0, b, c, 1_000_000));
    assert!(timestamps(Duration::MAX, ns(100)).is_err());
    assert!(timestamps(ns(0), ns(0)).is_err());
}
