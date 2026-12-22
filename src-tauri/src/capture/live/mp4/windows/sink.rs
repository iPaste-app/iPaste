use super::{
    codec, mf,
    route::{Adapters, Route, VideoDevice},
    Api, Frame, Settings,
};
use ::windows::core::{Result as WinResult, HSTRING};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

// A create-new byte stream keeps retries from truncating any pre-existing file.
// The writer releases its reference before this guard closes the file.
struct Output {
    file: mf::IMFByteStream,
    unfinished: Option<PathBuf>,
}

impl Output {
    fn create(api: &Api, path: &Path) -> Result<Self, String> {
        let name = HSTRING::from(path);
        if name.contains(&0) {
            return Err("Invalid MP4 path".into());
        }
        let file = api
            .create_file(&name)
            .map_err(|e| format!("MFCreateFile (MP4): {e}"))?;
        Ok(Self {
            file,
            unfinished: Some(path.to_owned()),
        })
    }

    fn commit(&mut self, verify: bool) -> Result<(), String> {
        // Finalize can succeed after a driver discarded every input. Check the
        // closed, short movie while the frames are still available for replay.
        let _ = unsafe { self.file.Close() };
        if verify {
            let path = self.unfinished.as_ref().ok_or("Inactive MP4 output")?;
            let valid = File::open(path)
                .and_then(|mut file| super::super::has_movie(&mut file))
                .map_err(|e| format!("Check MP4 output: {e}"))?;
            if !valid {
                return Err("H.264 encoder produced no playable samples".into());
            }
        }
        self.unfinished = None;
        Ok(())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if let Some(path) = &self.unfinished {
            let _ = unsafe { self.file.Close() };
            let _ = fs::remove_file(path);
        }
    }
}

pub(super) struct Sink {
    writer: Option<mf::IMFSinkWriter>,
    _device: Option<VideoDevice>,
    stream: u32,
    pub(super) route: Route,
    output: Output,
}

impl Sink {
    pub(super) fn open(
        api: &Api,
        settings: &Settings,
        adapters: &Adapters,
        route: Route,
    ) -> Result<Self, String> {
        let (input, target) =
            media_types(api, settings).map_err(|e| format!("NV12/H.264 types: {e}"))?;
        let attributes = api
            .attributes(6)
            .map_err(|e| format!("MFCreateAttributes: {e}"))?;
        let device = adapters.configure(api, route, &attributes)?;
        unsafe {
            attributes
                .SetGUID(
                    &mf::MF_TRANSCODE_CONTAINERTYPE,
                    &mf::MFTranscodeContainerType_MPEG4,
                )
                .map_err(|e| format!("Set MPEG-4 container: {e}"))?;
        }
        let parameters = if route.tuned {
            unsafe { attributes.SetUINT32(&mf::MF_LOW_LATENCY, 1) }
                .map_err(|e| format!("Set low latency: {e}"))?;
            Some(codec::parameters(api, settings).map_err(|e| format!("H.264 options: {e}"))?)
        } else {
            None
        };
        let output = Output::create(api, &settings.path)?;
        // Keep sink throttling enabled for backpressure. No callback means Finalize
        // waits until the codec has drained and the MP4 index has been written.
        unsafe {
            let writer = api
                .writer(&output.file, &attributes)
                .map_err(|e| format!("MFCreateSinkWriterFromURL (MP4): {e}"))?;
            let stream = writer
                .AddStream(&target)
                .map_err(|e| format!("AddStream (H.264): {e}"))?;
            writer
                .SetInputMediaType(stream, &input, parameters.as_ref())
                .map_err(|e| format!("SetInputMediaType (NV12 to H.264): {e}"))?;
            codec::configure(&writer, stream, route)?;
            writer
                .BeginWriting()
                .map_err(|e| format!("BeginWriting (H.264): {e}"))?;
            Ok(Self {
                writer: Some(writer),
                _device: device,
                stream,
                route,
                output,
            })
        }
    }

    pub(super) fn write(&mut self, api: &Api, frame: &Frame) -> Result<(), String> {
        // A replay shares only the immutable pixels, not a previous MFT's sample attributes.
        let sample = frame
            .sample(api)
            .map_err(|e| format!("Create NV12 sample: {e}"))?;
        let writer = self.writer.as_ref().ok_or("Inactive MP4 writer")?;
        unsafe { writer.WriteSample(self.stream, &sample) }
            .map_err(|e| format!("WriteSample (H.264 at {} ms): {e}", frame.time / 10_000))
    }

    pub(super) fn finish(&mut self, retained: Option<usize>) -> Result<(), String> {
        let writer = self.writer.take().ok_or("Inactive MP4 writer")?;
        unsafe { writer.Finalize() }.map_err(|e| format!("Finalize (MP4): {e}"))?;
        if let Some(expected) = retained {
            // Not every writer exposes statistics after Finalize. Where available,
            // catch partial output too: a one-frame MP4 can have both moov and mdat.
            let mut stats = mf::MF_SINK_WRITER_STATISTICS {
                cb: std::mem::size_of::<mf::MF_SINK_WRITER_STATISTICS>() as u32,
                ..Default::default()
            };
            if unsafe { writer.GetStatistics(self.stream, &mut stats) }.is_ok()
                && stats.qwNumSamplesReceived == expected as u64
                && stats.qwNumSamplesProcessed < stats.qwNumSamplesReceived
            {
                return Err(format!(
                    "MP4 received only {} of {expected} frames",
                    stats.qwNumSamplesProcessed
                ));
            }
        }
        drop(writer);
        self.output.commit(retained.is_some())
    }
}

impl Drop for Sink {
    fn drop(&mut self) {
        if let Some(writer) = &self.writer {
            // Cancellation discards queued samples instead of publishing a partial movie.
            let _ = unsafe { writer.Flush(self.stream) };
        }
    }
}

impl Frame {
    fn sample(&self, api: &Api) -> WinResult<mf::IMFSample> {
        unsafe {
            let sample = api.sample()?;
            sample.AddBuffer(&self.buffer)?;
            sample.SetSampleTime(self.time)?;
            sample.SetSampleDuration(self.duration)?;
            Ok(sample)
        }
    }
}

fn media_types(api: &Api, settings: &Settings) -> WinResult<(mf::IMFMediaType, mf::IMFMediaType)> {
    let layout = &settings.layout;
    let (width, height) = layout.size;
    // MFSetAttributeSize and MFSetAttributeRatio put the first value in the high 32 bits.
    let pair = |hi: u32, lo: u32| (u64::from(hi) << 32) | u64::from(lo);
    unsafe {
        let input = api.media_type()?;
        let target = api.media_type()?;
        for ty in [&input, &target] {
            ty.SetGUID(&mf::MF_MT_MAJOR_TYPE, &mf::MFMediaType_Video)?;
            ty.SetUINT64(&mf::MF_MT_FRAME_SIZE, pair(width, height))?;
            // Nominal rate for negotiation only. The MP4 timeline comes from
            // the caller's timestamps and durations, never a frame counter.
            ty.SetUINT64(&mf::MF_MT_FRAME_RATE, pair(settings.fps, 1))?;
            ty.SetUINT64(&mf::MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
            ty.SetUINT32(
                &mf::MF_MT_INTERLACE_MODE,
                mf::MFVideoInterlace_Progressive.0 as u32,
            )?;
            ty.SetUINT32(
                &mf::MF_MT_VIDEO_PRIMARIES,
                mf::MFVideoPrimaries_BT709.0 as u32,
            )?;
            ty.SetUINT32(
                &mf::MF_MT_TRANSFER_FUNCTION,
                mf::MFVideoTransFunc_709.0 as u32,
            )?;
            ty.SetUINT32(
                &mf::MF_MT_YUV_MATRIX,
                mf::MFVideoTransferMatrix_BT709.0 as u32,
            )?;
            ty.SetUINT32(
                &mf::MF_MT_VIDEO_NOMINAL_RANGE,
                mf::MFNominalRange_16_235.0 as u32,
            )?;
        }
        input.SetGUID(&mf::MF_MT_SUBTYPE, &mf::MFVideoFormat_NV12)?;
        input.SetUINT32(&mf::MF_MT_DEFAULT_STRIDE, layout.stride)?;
        input.SetUINT32(&mf::MF_MT_SAMPLE_SIZE, layout.bytes)?;
        input.SetUINT32(&mf::MF_MT_FIXED_SIZE_SAMPLES, 1)?;
        input.SetUINT32(&mf::MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
        target.SetGUID(&mf::MF_MT_SUBTYPE, &mf::MFVideoFormat_H264)?;
        target.SetUINT32(&mf::MF_MT_AVG_BITRATE, settings.bitrate)?;
        target.SetUINT32(
            &mf::MF_MT_MPEG2_PROFILE,
            mf::eAVEncH264VProfile_Main.0 as u32,
        )?;
        Ok((input, target))
    }
}
