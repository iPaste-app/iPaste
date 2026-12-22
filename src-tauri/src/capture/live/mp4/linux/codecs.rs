use super::ffi::Api;
use std::{
    collections::VecDeque,
    ffi::CStr,
    fs::File,
    os::fd::AsRawFd,
    sync::Mutex,
    time::{Duration, Instant},
};

pub(super) type Factory = &'static CStr;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Settings {
    pub(super) size: (u32, u32),
    pub(super) fps: u32,
    pub(super) bitrate: u32,
}

// A hardware encoder may fail only at EOS. Don't immediately pick it again
// after a successful fallback in the short probe, possibly on another worker.
// This one-shot hint never holds a device, pipeline, fd or frame.
static RECENT: Mutex<Option<(Settings, Factory, Instant)>> = Mutex::new(None);

impl Settings {
    pub(super) fn remember(self, factory: Factory) {
        if let Ok(mut recent) = RECENT.try_lock() {
            *recent = Some((self, factory, Instant::now()));
        }
    }

    pub(super) fn pipelines(self, api: &Api, file: &File) -> VecDeque<(Factory, String)> {
        let preferred = RECENT
            .try_lock()
            .ok()
            .and_then(|mut recent| recent.take())
            .filter(|(settings, _, at)| *settings == self && at.elapsed() < Duration::from_secs(60))
            .map(|(_, factory, _)| factory);
        let (width, height) = self.size;
        let fps = self.fps;
        let bitrate = self.bitrate;
        // OpenH264 counts bits/s, the other encoders count kbit/s. Only
        // byte-stream encoders require h264parse to produce AVC access units.
        let kbps = bitrate.div_ceil(1_000);
        let va = format!("rate-control=cbr bitrate={kbps} ! h264parse");
        let codecs = [
            (c"vah264enc", "NV12", va.clone()),
            (c"vah264lpenc", "NV12", va),
            (
                c"nvh264enc",
                "NV12",
                format!("rc-mode=cbr bitrate={kbps} zerolatency=true"),
            ),
            (c"qsvh264enc", "NV12", format!("bitrate={kbps}")),
            (
                c"vaapih264enc",
                "NV12",
                format!("rate-control=cbr bitrate={kbps}"),
            ),
            (
                c"x264enc",
                "I420",
                format!("tune=zerolatency speed-preset=veryfast bitrate={kbps}"),
            ),
            (
                c"openh264enc",
                "I420",
                format!("rate-control=bitrate bitrate={bitrate} ! h264parse"),
            ),
        ];
        let fd = file.as_raw_fd();
        let mut choices = VecDeque::new();
        for (factory, format, properties) in codecs {
            if !api.has_element(factory) {
                continue;
            }
            let name = factory.to_string_lossy();
            // Only fixed plugin names, properties and integers enter the parser.
            let description = format!(
                "appsrc name=frames format=time do-timestamp=false block=false emit-signals=false \
                 caps=\"video/x-raw,format=RGBA,width={width},height={height},framerate={fps}/1,\
                 pixel-aspect-ratio=1/1,interlace-mode=progressive\" ! videoconvert ! \
                 video/x-raw,format={format} ! {name} {properties} ! \
                 video/x-h264,stream-format=avc,alignment=au ! \
                 mp4mux trak-timescale=1000000 movie-timescale=1000000 ! \
                 fdsink fd={fd} sync=false async=false"
            );
            if preferred == Some(factory) {
                choices.push_front((factory, description));
            } else {
                choices.push_back((factory, description));
            }
        }
        choices
    }
}
